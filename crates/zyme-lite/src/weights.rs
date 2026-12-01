//! Reading a safetensors file's f32 tensors: SD 1.5's text encoder, the one
//! set of weights Zyme Lite still runs itself ([`crate::clip`]).
//!
//! *Read, not mapped,* tensor by tensor in file order, so the peak is the
//! weights themselves (about 490 MB), dropped once the prompt is encoded.

use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;

use serde::Deserialize;

use crate::Error;

#[derive(Deserialize)]
struct Entry {
    dtype: String,
    shape: Vec<usize>,
    data_offsets: [u64; 2],
}

/// One tensor: its shape and its values, row-major.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Weight {
    pub shape: Vec<usize>,
    pub values: Vec<f32>,
}

/// The f32 tensors in the safetensors file at `path` whose names `keep`
/// accepts. Tensors of any other type (the text encoder's I64
/// `position_ids`) are skipped.
pub(crate) fn read(path: &Path, keep: impl Fn(&str) -> bool) -> Result<HashMap<String, Weight>, Error> {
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
        if entry.dtype != "F32" {
            continue;
        }
        let [start, end] = entry.data_offsets;
        let expected = entry.shape.iter().product::<usize>() * 4;
        if end < start || (end - start) as usize != expected {
            return Err(bad(format!("{name} holds {} bytes for its shape's {expected}", end.saturating_sub(start))));
        }
        file.seek(SeekFrom::Start(data + start)).map_err(io)?;
        buffer.resize(expected, 0);
        file.read_exact(&mut buffer).map_err(io)?;
        let values = buffer.as_chunks::<4>().0.iter().map(|&bytes| f32::from_le_bytes(bytes)).collect();
        tensors.insert(name, Weight { shape: entry.shape, values });
    }
    Ok(tensors)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::io::Write;

    /// A safetensors file of `tensors` (name, dtype name, shape, bytes).
    pub(crate) fn file(name: &str, tensors: &[(&str, &str, Vec<usize>, Vec<u8>)]) -> std::path::PathBuf {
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

    pub(crate) fn f32s(values: &[f32]) -> Vec<u8> {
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
        assert_eq!(tensors["a.weight"], Weight { shape: vec![2, 2], values: vec![1.0, 2.0, 3.0, 4.0] });
        Ok(())
    }

    #[test]
    fn refuses_a_tensor_whose_bytes_dont_fit_its_shape() {
        let path = file("short", &[("a", "F32", vec![3], f32s(&[1.0, 2.0]))]);
        let result = read(&path, |_| true);
        let _ = std::fs::remove_file(&path);
        assert!(matches!(result, Err(Error::Weights(_))));
    }
}
