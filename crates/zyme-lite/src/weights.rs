//! Reading safetensors files into tensors, and fusing the LCM LoRA into the
//! UNet's.
//!
//! *Read, not mapped:* candle's own loader maps the file and copies each
//! tensor out, so while a model is built both the copies and the mapped
//! pages count in the process's memory: the UNet alone would peak near
//! 7 GB. Reading tensor by tensor keeps the peak at the weights themselves.
//! It also gives the fusion owned tensors to change.

use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;

use candle_core::{DType, Device, Tensor};
use serde::Deserialize;

use crate::Error;

#[derive(Deserialize)]
struct Entry {
    dtype: String,
    shape: Vec<usize>,
    data_offsets: [u64; 2],
}

/// The tensors in the safetensors file at `path` whose names `keep`
/// accepts, as stored (F32, F16 or BF16; anything else is skipped).
pub(crate) fn read(path: &Path, keep: impl Fn(&str) -> bool) -> Result<HashMap<String, Tensor>, Error> {
    let io = |e| Error::io(path, e);
    let bad = |reason: String| Error::Weights(format!("{}: {reason}", path.display()));
    let mut file = BufReader::new(File::open(path).map_err(io)?);
    let mut size = [0u8; 8];
    file.read_exact(&mut size).map_err(io)?;
    let size = u64::from_le_bytes(size);
    if size > 100_000_000 {
        return Err(bad(format!("a header of {size} bytes")));
    }
    let mut header = vec![0u8; size as usize];
    file.read_exact(&mut header).map_err(io)?;
    let header: HashMap<String, serde_json::Value> =
        serde_json::from_slice(&header).map_err(|e| bad(format!("header: {e}")))?;
    let mut entries: Vec<(String, Entry)> = header
        .into_iter()
        .filter(|(name, _)| name != "__metadata__" && keep(name))
        .map(|(name, value)| serde_json::from_value(value).map(|entry| (name, entry)))
        .collect::<Result<_, _>>()
        .map_err(|e| bad(format!("header: {e}")))?;
    // In file order, so the reads go forward.
    entries.sort_by_key(|(_, entry)| entry.data_offsets[0]);
    let data = 8 + size;
    let mut tensors = HashMap::with_capacity(entries.len());
    let mut buffer = Vec::new();
    for (name, entry) in entries {
        let dtype = match entry.dtype.as_str() {
            "F32" => DType::F32,
            "F16" => DType::F16,
            "BF16" => DType::BF16,
            _ => continue,
        };
        let [start, end] = entry.data_offsets;
        let expected = entry.shape.iter().product::<usize>() * dtype.size_in_bytes();
        if end < start || (end - start) as usize != expected {
            return Err(bad(format!("{name} holds {} bytes for its shape's {expected}", end.saturating_sub(start))));
        }
        file.seek(SeekFrom::Start(data + start)).map_err(io)?;
        buffer.resize(expected, 0);
        file.read_exact(&mut buffer).map_err(io)?;
        let tensor = Tensor::from_raw_buffer(&buffer, dtype, &entry.shape, &Device::Cpu)?;
        tensors.insert(name, tensor);
    }
    Ok(tensors)
}

/// The LoRA's name for the UNet layer whose weight is `weight`:
/// kohya's, the layer's path with its dots as underscores
/// (`down_blocks.0.attentions.0.proj_in.weight` →
/// `lora_unet_down_blocks_0_attentions_0_proj_in`).
fn kohya(weight: &str) -> Option<String> {
    weight.strip_suffix(".weight").map(|layer| format!("lora_unet_{}", layer.replace('.', "_")))
}

/// Adds the LoRA in `lora` to the UNet's weights in `unet`, layer by layer:
/// W += (alpha / rank) · up · down, as diffusers' `fuse_lora` does at its
/// scale of one. Every LoRA layer must find its UNet layer, with a shape
/// that fits. Returns how many layers were fused.
pub(crate) fn fuse_lora(unet: &mut HashMap<String, Tensor>, lora: &HashMap<String, Tensor>) -> Result<usize, Error> {
    let by_kohya: HashMap<String, String> =
        unet.keys().filter_map(|name| kohya(name).map(|kohya| (kohya, name.clone()))).collect();
    let layers: Vec<&str> = lora.keys().filter_map(|key| key.strip_suffix(".lora_down.weight")).collect();
    let part = |layer: &str, part: &str| {
        lora.get(&format!("{layer}.{part}")).ok_or_else(|| Error::Weights(format!("the LoRA's {layer} has no {part}")))
    };
    for &layer in &layers {
        let name =
            by_kohya.get(layer).ok_or_else(|| Error::Weights(format!("the LoRA's {layer} matches no UNet layer")))?;
        let down = part(layer, "lora_down.weight")?.to_dtype(DType::F32)?;
        let up = part(layer, "lora_up.weight")?.to_dtype(DType::F32)?;
        let rank = down.dim(0)?;
        let alpha = part(layer, "alpha")?.to_dtype(DType::F32)?.to_scalar::<f32>()?;
        let weight = &unet[name];
        let delta = up.flatten_from(1)?.matmul(&down.flatten_from(1)?)?;
        if delta.elem_count() != weight.elem_count() || delta.dim(0)? != weight.dim(0)? {
            return Err(Error::Weights(format!(
                "the LoRA's {layer} is {:?}, its UNet layer {:?}",
                delta.dims(),
                weight.dims()
            )));
        }
        let fused = (weight + (delta.reshape(weight.shape())? * f64::from(alpha / rank as f32))?)?;
        unet.insert(name.clone(), fused);
    }
    Ok(layers.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// A safetensors file of `tensors` (name, dtype name, shape, bytes).
    fn file(name: &str, tensors: &[(&str, &str, Vec<usize>, Vec<u8>)]) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!("zyme-lite-{name}-{}.safetensors", std::process::id()));
        let mut header = serde_json::Map::new();
        header.insert("__metadata__".into(), serde_json::json!({"format": "pt"}));
        let mut offset = 0;
        for (name, dtype, shape, bytes) in tensors {
            let end = offset + bytes.len();
            header.insert(
                (*name).into(),
                serde_json::json!({"dtype": dtype, "shape": shape, "data_offsets": [offset, end]}),
            );
            offset = end;
        }
        let header = serde_json::to_vec(&header).expect("header");
        let mut out = File::create(&path).expect("file");
        out.write_all(&(header.len() as u64).to_le_bytes()).expect("size");
        out.write_all(&header).expect("header");
        for (_, _, _, bytes) in tensors {
            out.write_all(bytes).expect("data");
        }
        path
    }

    fn f32s(values: &[f32]) -> Vec<u8> {
        values.iter().flat_map(|value| value.to_le_bytes()).collect()
    }

    #[test]
    fn reads_what_it_keeps() -> Result<(), Error> {
        let path = file(
            "read",
            &[
                ("a.weight", "F32", vec![2, 2], f32s(&[1.0, 2.0, 3.0, 4.0])),
                ("b.weight", "F32", vec![1], f32s(&[5.0])),
                ("ids", "I64", vec![1], 7i64.to_le_bytes().to_vec()),
            ],
        );
        let tensors = read(&path, |name| name != "b.weight")?;
        let _ = std::fs::remove_file(&path);
        assert_eq!(tensors.len(), 1, "b was left out, and the I64 skipped");
        assert_eq!(tensors["a.weight"].to_vec2::<f32>()?, vec![vec![1.0, 2.0], vec![3.0, 4.0]]);
        Ok(())
    }

    #[test]
    fn refuses_a_tensor_whose_bytes_dont_fit_its_shape() {
        let path = file("short", &[("a", "F32", vec![3], f32s(&[1.0, 2.0]))]);
        let result = read(&path, |_| true);
        let _ = std::fs::remove_file(&path);
        assert!(matches!(result, Err(Error::Weights(_))));
    }

    #[test]
    fn names_layers_as_kohya() {
        assert_eq!(
            kohya("down_blocks.0.attentions.0.transformer_blocks.0.attn1.to_out.0.weight").as_deref(),
            Some("lora_unet_down_blocks_0_attentions_0_transformer_blocks_0_attn1_to_out_0")
        );
        assert_eq!(kohya("conv_in.bias"), None);
    }

    #[test]
    fn fuses_up_times_down_scaled_by_alpha_over_rank() -> Result<(), Error> {
        let device = Device::Cpu;
        // A 2 × 3 linear layer and a rank-1 LoRA with alpha 2: scale 2.
        let mut unet = HashMap::from([
            ("mid.proj.weight".to_owned(), Tensor::zeros((2, 3), DType::F32, &device)?),
            ("mid.proj.bias".to_owned(), Tensor::ones(2, DType::F32, &device)?),
        ]);
        let lora = HashMap::from([
            (
                "lora_unet_mid_proj.lora_down.weight".to_owned(),
                Tensor::new(&[[1.0f32, 2.0, 3.0]], &device)?.to_dtype(DType::F16)?,
            ),
            ("lora_unet_mid_proj.lora_up.weight".to_owned(), Tensor::new(&[[1.0f32], [-1.0]], &device)?),
            ("lora_unet_mid_proj.alpha".to_owned(), Tensor::new(2.0f32, &device)?),
        ]);
        assert_eq!(fuse_lora(&mut unet, &lora)?, 1);
        assert_eq!(unet["mid.proj.weight"].to_vec2::<f32>()?, vec![vec![2.0, 4.0, 6.0], vec![-2.0, -4.0, -6.0]]);
        assert_eq!(unet["mid.proj.bias"].to_vec1::<f32>()?, vec![1.0, 1.0]);
        Ok(())
    }

    #[test]
    fn a_lora_layer_with_no_unet_layer_is_an_error() -> Result<(), Error> {
        let device = Device::Cpu;
        let mut unet = HashMap::from([("a.weight".to_owned(), Tensor::zeros((1, 1), DType::F32, &device)?)]);
        let lora = HashMap::from([
            ("lora_unet_b.lora_down.weight".to_owned(), Tensor::ones((1, 1), DType::F32, &device)?),
            ("lora_unet_b.lora_up.weight".to_owned(), Tensor::ones((1, 1), DType::F32, &device)?),
            ("lora_unet_b.alpha".to_owned(), Tensor::new(1.0f32, &device)?),
        ]);
        assert!(matches!(fuse_lora(&mut unet, &lora), Err(Error::Weights(_))));
        Ok(())
    }
}
