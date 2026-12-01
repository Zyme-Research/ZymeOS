//! SD 1.5's text encoder, CLIP ViT-L/14's text transformer, in plain Rust:
//! the prompt's embedding, (77, 768), computed once at load ([459]).
//!
//! *Why here and not on ONNX Runtime:* the three models a picture runs
//! (the VAE's encoder, the UNet, TAESD's decoder) are ONNX files, but the
//! text encoder never was: it ran on candle for both engines, once a load,
//! from SD 1.5's own `text_encoder.safetensors`. With candle gone, an ONNX
//! export of it would be a new file in the release, fetched and pinned,
//! for one prompt encoded once. This is the same transformer written out,
//! as transformers' `CLIPTextModel` and candle's `ClipTextTransformer` run
//! it: token and position embeddings; twelve layers of pre-norm causal
//! self-attention (twelve heads) and a QuickGELU MLP, each added back; a
//! final layer norm. About 6.5 GFLOP: under a second on a few threads, next
//! to the UNet's seconds a step.
//!
//! Checked against candle's own on the real weights before candle left
//! (`apps/lite.md` §3): the same embedding to float rounding.

use std::collections::HashMap;

use crate::Error;
use crate::weights::Weight;

/// The transformer's sizes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Config {
    pub vocab: usize,
    pub width: usize,
    pub heads: usize,
    pub layers: usize,
    pub inner: usize,
    pub positions: usize,
}

impl Config {
    /// SD 1.5's (`text_encoder/config.json`).
    pub const SD15: Config = Config { vocab: 49_408, width: 768, heads: 12, layers: 12, inner: 3072, positions: 77 };
}

/// Layer norm's epsilon, transformers' `layer_norm_eps`.
const EPS: f32 = 1e-5;

/// A linear layer: `out × inp` weights, row-major, and `out` biases.
struct Linear {
    out: usize,
    inp: usize,
    weight: Vec<f32>,
    bias: Vec<f32>,
}

struct Norm {
    weight: Vec<f32>,
    bias: Vec<f32>,
}

struct Layer {
    norm1: Norm,
    q: Linear,
    k: Linear,
    v: Linear,
    out: Linear,
    norm2: Norm,
    fc1: Linear,
    fc2: Linear,
}

/// The text encoder, its weights in memory.
pub(crate) struct TextEncoder {
    config: Config,
    token: Vec<f32>,
    position: Vec<f32>,
    layers: Vec<Layer>,
    last: Norm,
}

/// Takes the weights out of a safetensors file's tensors, each checked
/// against the shape the config gives it.
struct Taker {
    weights: HashMap<String, Weight>,
}

impl Taker {
    fn take(&mut self, name: &str, shape: &[usize]) -> Result<Vec<f32>, Error> {
        let weight =
            self.weights.remove(name).ok_or_else(|| Error::Weights(format!("the text encoder has no {name}")))?;
        if weight.shape != shape {
            return Err(Error::Weights(format!("the text encoder's {name} is {:?}, not {shape:?}", weight.shape)));
        }
        Ok(weight.values)
    }

    fn linear(&mut self, name: &str, out: usize, inp: usize) -> Result<Linear, Error> {
        let weight = self.take(&format!("{name}.weight"), &[out, inp])?;
        let bias = self.take(&format!("{name}.bias"), &[out])?;
        Ok(Linear { out, inp, weight, bias })
    }

    fn norm(&mut self, name: &str, width: usize) -> Result<Norm, Error> {
        Ok(Norm {
            weight: self.take(&format!("{name}.weight"), &[width])?,
            bias: self.take(&format!("{name}.bias"), &[width])?,
        })
    }
}

impl TextEncoder {
    /// From the tensors of `text_encoder.safetensors` (transformers' names,
    /// `text_model.…`).
    pub(crate) fn new(weights: HashMap<String, Weight>, config: Config) -> Result<TextEncoder, Error> {
        let Config { vocab, width, layers, inner, positions, .. } = config;
        let mut taker = Taker { weights };
        let token = taker.take("text_model.embeddings.token_embedding.weight", &[vocab, width])?;
        let position = taker.take("text_model.embeddings.position_embedding.weight", &[positions, width])?;
        let layers = (0..layers)
            .map(|index| {
                let at = format!("text_model.encoder.layers.{index}");
                Ok(Layer {
                    norm1: taker.norm(&format!("{at}.layer_norm1"), width)?,
                    q: taker.linear(&format!("{at}.self_attn.q_proj"), width, width)?,
                    k: taker.linear(&format!("{at}.self_attn.k_proj"), width, width)?,
                    v: taker.linear(&format!("{at}.self_attn.v_proj"), width, width)?,
                    out: taker.linear(&format!("{at}.self_attn.out_proj"), width, width)?,
                    norm2: taker.norm(&format!("{at}.layer_norm2"), width)?,
                    fc1: taker.linear(&format!("{at}.mlp.fc1"), inner, width)?,
                    fc2: taker.linear(&format!("{at}.mlp.fc2"), width, inner)?,
                })
            })
            .collect::<Result<_, Error>>()?;
        let last = taker.norm("text_model.final_layer_norm", width)?;
        Ok(TextEncoder { config, token, position, layers, last })
    }

    /// The last hidden state for `ids` (at most the config's positions):
    /// `ids.len() × width` values, row-major, worked on `threads` threads.
    pub(crate) fn encode(&self, ids: &[u32], threads: usize) -> Result<Vec<f32>, Error> {
        let Config { vocab, width, positions, .. } = self.config;
        let rows = ids.len();
        if rows == 0 || rows > positions {
            return Err(Error::Weights(format!("{rows} tokens, where the text encoder takes 1 to {positions}")));
        }
        let mut x = Vec::with_capacity(rows * width);
        for (at, &id) in ids.iter().enumerate() {
            let id = id as usize;
            if id >= vocab {
                return Err(Error::Weights(format!("token {id} is past the vocabulary's {vocab}")));
            }
            let token = &self.token[id * width..][..width];
            let position = &self.position[at * width..][..width];
            x.extend(token.iter().zip(position).map(|(t, p)| t + p));
        }
        for layer in &self.layers {
            let normed = norm(&x, width, &layer.norm1);
            let attended = self.attend(&normed, rows, layer, threads);
            add(&mut x, &linear(&attended, rows, &layer.out, threads));
            let normed = norm(&x, width, &layer.norm2);
            let mut inner = linear(&normed, rows, &layer.fc1, threads);
            inner.iter_mut().for_each(|value| *value = quick_gelu(*value));
            add(&mut x, &linear(&inner, rows, &layer.fc2, threads));
        }
        Ok(norm(&x, width, &self.last))
    }

    /// Causal self-attention over `x` (`rows × width`, already normed),
    /// before the output projection: each head's softmax of the scaled
    /// queries against the keys at and before each position, over the
    /// values.
    fn attend(&self, x: &[f32], rows: usize, layer: &Layer, threads: usize) -> Vec<f32> {
        let Config { width, heads, .. } = self.config;
        let size = width / heads;
        // As transformers scales it: the queries, by 1/√size, before the product.
        let scale = (size as f64).powf(-0.5) as f32;
        let mut q = linear(x, rows, &layer.q, threads);
        q.iter_mut().for_each(|value| *value *= scale);
        let (k, v) = (linear(x, rows, &layer.k, threads), linear(x, rows, &layer.v, threads));
        let mut out = vec![0f32; rows * width];
        let mut scores = vec![0f32; rows];
        for head in 0..heads {
            let at = |row: usize| row * width + head * size;
            for i in 0..rows {
                let query = &q[at(i)..][..size];
                let scores = &mut scores[..=i];
                for (j, score) in scores.iter_mut().enumerate() {
                    *score = dot(query, &k[at(j)..][..size]);
                }
                let most = scores.iter().copied().fold(f32::NEG_INFINITY, f32::max);
                scores.iter_mut().for_each(|score| *score = (*score - most).exp());
                let sum: f32 = scores.iter().sum();
                let into = &mut out[at(i)..][..size];
                for (j, &score) in scores.iter().enumerate() {
                    let weight = score / sum;
                    into.iter_mut().zip(&v[at(j)..][..size]).for_each(|(o, v)| *o += weight * v);
                }
            }
        }
        out
    }
}

/// transformers' `quick_gelu`: x · σ(1.702 x).
fn quick_gelu(x: f32) -> f32 {
    x / (1.0 + (-1.702 * x).exp())
}

/// `x += y`, value by value.
fn add(x: &mut [f32], y: &[f32]) {
    x.iter_mut().zip(y).for_each(|(x, y)| *x += y);
}

/// Each row of `x` (`width` long) normalised to mean 0 and variance 1, then
/// scaled and shifted by the norm's weights.
fn norm(x: &[f32], width: usize, norm: &Norm) -> Vec<f32> {
    let mut out = Vec::with_capacity(x.len());
    for row in x.chunks_exact(width) {
        let mean = row.iter().sum::<f32>() / width as f32;
        let variance = row.iter().map(|value| (value - mean) * (value - mean)).sum::<f32>() / width as f32;
        let inverse = 1.0 / (variance + EPS).sqrt();
        out.extend(
            row.iter().zip(&norm.weight).zip(&norm.bias).map(|((value, w), b)| (value - mean) * inverse * w + b),
        );
    }
    out
}

/// `x` (`rows × inp`) through `layer`: `rows × out`, the rows shared out
/// among `threads` threads.
fn linear(x: &[f32], rows: usize, layer: &Linear, threads: usize) -> Vec<f32> {
    let mut out = vec![0f32; rows * layer.out];
    let per = rows.div_ceil(threads.clamp(1, rows.max(1)));
    std::thread::scope(|scope| {
        for (inputs, outputs) in x.chunks(per * layer.inp).zip(out.chunks_mut(per * layer.out)) {
            scope.spawn(move || {
                for (input, output) in inputs.chunks_exact(layer.inp).zip(outputs.chunks_exact_mut(layer.out)) {
                    let weights = layer.weight.chunks_exact(layer.inp);
                    for ((value, weights), bias) in output.iter_mut().zip(weights).zip(&layer.bias) {
                        *value = dot(input, weights) + bias;
                    }
                }
            });
        }
    });
    out
}

/// The dot product of two rows, summed in sixteen lanes so it vectorises.
fn dot(a: &[f32], b: &[f32]) -> f32 {
    let (lanes_a, rest_a) = a.as_chunks::<16>();
    let (lanes_b, rest_b) = b.as_chunks::<16>();
    let mut sums = [0f32; 16];
    for (x, y) in lanes_a.iter().zip(lanes_b) {
        for lane in 0..16 {
            sums[lane] += x[lane] * y[lane];
        }
    }
    sums.iter().sum::<f32>() + rest_a.iter().zip(rest_b).map(|(x, y)| x * y).sum::<f32>()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SMALL: Config = Config { vocab: 11, width: 8, heads: 2, layers: 2, inner: 12, positions: 6 };

    /// Every tensor a `config` encoder has, its values drawn from a seeded
    /// sequence (no randomness in the test).
    fn weights(config: Config) -> HashMap<String, Weight> {
        let Config { vocab, width, layers, inner, positions, .. } = config;
        let mut state = 12_345u32;
        let mut tensor = |shape: Vec<usize>, scale: f32| {
            let values = (0..shape.iter().product::<usize>())
                .map(|_| {
                    state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    ((state >> 8) as f32 / (1 << 24) as f32 - 0.5) * scale
                })
                .collect();
            Weight { shape, values }
        };
        let mut all = HashMap::new();
        all.insert("text_model.embeddings.token_embedding.weight".into(), tensor(vec![vocab, width], 2.0));
        all.insert("text_model.embeddings.position_embedding.weight".into(), tensor(vec![positions, width], 0.5));
        for index in 0..layers {
            let at = format!("text_model.encoder.layers.{index}");
            for (name, out, inp) in [
                ("self_attn.q_proj", width, width),
                ("self_attn.k_proj", width, width),
                ("self_attn.v_proj", width, width),
                ("self_attn.out_proj", width, width),
                ("mlp.fc1", inner, width),
                ("mlp.fc2", width, inner),
            ] {
                all.insert(format!("{at}.{name}.weight"), tensor(vec![out, inp], 0.6));
                all.insert(format!("{at}.{name}.bias"), tensor(vec![out], 0.2));
            }
            for name in ["layer_norm1", "layer_norm2"] {
                all.insert(format!("{at}.{name}.weight"), tensor(vec![width], 0.4));
                all.insert(format!("{at}.{name}.bias"), tensor(vec![width], 0.2));
            }
        }
        all.insert(
            "text_model.final_layer_norm.weight".into(),
            Weight { shape: vec![width], values: vec![1.0; width] },
        );
        all.insert("text_model.final_layer_norm.bias".into(), Weight { shape: vec![width], values: vec![0.0; width] });
        all
    }

    #[test]
    fn a_position_sees_only_itself_and_what_came_before() -> Result<(), Error> {
        let encoder = TextEncoder::new(weights(SMALL), SMALL)?;
        let a = encoder.encode(&[1, 4, 7, 2], 2)?;
        let b = encoder.encode(&[1, 4, 9, 3], 2)?;
        let width = SMALL.width;
        assert_eq!(a.len(), 4 * width);
        assert_eq!(&a[..2 * width], &b[..2 * width], "the first two tokens are the same, so their rows are");
        assert_ne!(&a[2 * width..], &b[2 * width..], "the third differs");
        Ok(())
    }

    #[test]
    fn the_threads_share_the_work_without_changing_it() -> Result<(), Error> {
        let encoder = TextEncoder::new(weights(SMALL), SMALL)?;
        let ids = [3, 1, 4, 1, 5, 9];
        let one = encoder.encode(&ids, 1)?;
        for threads in [2, 3, 6, 16] {
            assert_eq!(encoder.encode(&ids, threads)?, one, "{threads} threads");
        }
        Ok(())
    }

    #[test]
    fn the_last_norm_leaves_each_row_at_mean_0_and_variance_1() -> Result<(), Error> {
        let encoder = TextEncoder::new(weights(SMALL), SMALL)?;
        let out = encoder.encode(&[0, 10, 5], 1)?;
        for row in out.as_chunks::<{ SMALL.width }>().0 {
            let mean = row.iter().sum::<f32>() / row.len() as f32;
            let variance = row.iter().map(|v| (v - mean) * (v - mean)).sum::<f32>() / row.len() as f32;
            assert!(mean.abs() < 1e-5 && (variance - 1.0).abs() < 1e-3, "{mean} {variance}");
        }
        Ok(())
    }

    #[test]
    fn the_first_position_attends_to_itself_alone() {
        // One row: its softmax is 1, so attention gives its own value row.
        let encoder = TextEncoder::new(weights(SMALL), SMALL).expect("encoder");
        let layer = &encoder.layers[0];
        let x: Vec<f32> = (0..SMALL.width).map(|i| i as f32 * 0.1 - 0.3).collect();
        let attended = encoder.attend(&x, 1, layer, 1);
        assert_eq!(attended, linear(&x, 1, &layer.v, 1));
    }

    #[test]
    fn a_linear_layer_is_weights_times_input_plus_bias() {
        let layer = Linear { out: 2, inp: 3, weight: vec![1.0, 2.0, 3.0, -1.0, 0.0, 1.0], bias: vec![0.5, -0.5] };
        assert_eq!(linear(&[1.0, 1.0, 2.0, 0.0, 1.0, 0.0], 2, &layer, 2), [9.5, 0.5, 2.5, -0.5]);
        let long: Vec<f32> = (0..37).map(|i| i as f32).collect();
        assert_eq!(dot(&long, &[1.0; 37]), (0..37).sum::<i32>() as f32);
        assert!((quick_gelu(0.0)).abs() < f32::EPSILON && quick_gelu(10.0) > 9.99);
    }

    #[test]
    fn missing_or_misshapen_weights_are_refused() {
        let mut missing = weights(SMALL);
        missing.remove("text_model.encoder.layers.1.mlp.fc2.bias");
        assert!(matches!(TextEncoder::new(missing, SMALL), Err(Error::Weights(e)) if e.contains("fc2.bias")));
        let mut wrong = weights(SMALL);
        wrong.insert("text_model.final_layer_norm.bias".into(), Weight { shape: vec![3], values: vec![0.0; 3] });
        assert!(matches!(TextEncoder::new(wrong, SMALL), Err(Error::Weights(_))));
        let encoder = TextEncoder::new(weights(SMALL), SMALL).expect("encoder");
        assert!(encoder.encode(&[1; 7], 1).is_err(), "past the positions");
        assert!(encoder.encode(&[11], 1).is_err(), "past the vocabulary");
    }
}
