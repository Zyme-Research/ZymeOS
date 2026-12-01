//! Just enough of the ONNX file format to find a model's weights: where
//! each initializer's values lie in the file's bytes, by name, shape and
//! type. The mix ([`crate::model::mix`]) rewrites them in place.
//!
//! An ONNX file is a protobuf `ModelProto`. Its `graph` (field 7) holds
//! `initializer`s (field 5), each a `TensorProto`: `dims` (1), `data_type`
//! (2), `float_data` (4, packed), `name` (8), `raw_data` (9) and
//! `data_location` (14, external data, which these files don't use). Every
//! other field is stepped over by its wire type, untouched.

use std::ops::Range;

/// `TensorProto.DataType.FLOAT`.
pub(crate) const FLOAT: u64 = 1;

/// One weight as the file holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Initializer {
    pub name: String,
    /// Its shape, as written (varints, packed or not).
    pub dims: Vec<u64>,
    pub data_type: u64,
    /// Whether its values are `raw_data` (little-endian bytes) rather than
    /// `float_data` (packed f32s); either way 4 bytes a value.
    pub raw: bool,
    /// Where its values lie in the file.
    pub data: Range<usize>,
}

/// Every initializer of the model in `bytes`, in the file's order.
pub(crate) fn initializers(bytes: &[u8]) -> Result<Vec<Initializer>, String> {
    let mut found = Vec::new();
    for field in Fields::new(bytes, 0) {
        let field = field?;
        if field.number != 7 {
            continue;
        }
        let Value::Bytes(graph) = field.value else { return Err("the graph isn't a message".into()) };
        for field in Fields::new(&bytes[graph.clone()], graph.start) {
            let field = field?;
            if field.number != 5 {
                continue;
            }
            let Value::Bytes(tensor) = field.value else { return Err("an initializer isn't a message".into()) };
            found.push(initializer(bytes, tensor)?);
        }
    }
    Ok(found)
}

/// The `TensorProto` at `at` in `bytes`.
fn initializer(bytes: &[u8], at: Range<usize>) -> Result<Initializer, String> {
    let mut tensor = Initializer { name: String::new(), dims: Vec::new(), data_type: 0, raw: false, data: 0..0 };
    let mut data = None;
    for field in Fields::new(&bytes[at.clone()], at.start) {
        let field = field?;
        match (field.number, field.value) {
            (1, Value::Varint(dim)) => tensor.dims.push(dim),
            (1, Value::Bytes(packed)) => {
                let mut rest = &bytes[packed];
                while !rest.is_empty() {
                    tensor.dims.push(varint(&mut rest)?);
                }
            }
            (2, Value::Varint(data_type)) => tensor.data_type = data_type,
            (4, Value::Bytes(values)) => data = Some((false, values)),
            (4, _) => return Err("float_data that isn't packed".into()),
            (8, Value::Bytes(name)) => {
                tensor.name = String::from_utf8(bytes[name].to_vec()).map_err(|_| "a name that isn't UTF-8")?;
            }
            (9, Value::Bytes(values)) => data = Some((true, values)),
            (14, Value::Varint(location)) if location != 0 => {
                return Err(format!("{} keeps its data outside the file", tensor.name));
            }
            _ => {}
        }
    }
    let Some((raw, data)) = data else { return Err(format!("{} holds no values", tensor.name)) };
    Ok(Initializer { raw, data, ..tensor })
}

/// A field's value by its wire type.
enum Value {
    Varint(u64),
    /// A length-delimited field: where its bytes lie.
    Bytes(Range<usize>),
    /// A fixed 32- or 64-bit field, stepped over.
    Fixed,
}

struct Field {
    number: u64,
    value: Value,
}

/// The fields of one message, `bytes`, which begins at `offset` in the
/// whole file (so the ranges given are the file's).
struct Fields<'a> {
    bytes: &'a [u8],
    offset: usize,
    at: usize,
}

impl<'a> Fields<'a> {
    fn new(bytes: &'a [u8], offset: usize) -> Fields<'a> {
        Fields { bytes, offset, at: 0 }
    }

    fn next_field(&mut self) -> Result<Field, String> {
        let mut rest = &self.bytes[self.at..];
        let before = rest.len();
        let key = varint(&mut rest)?;
        let value = match key & 7 {
            0 => Value::Varint(varint(&mut rest)?),
            1 => {
                skip(&mut rest, 8)?;
                Value::Fixed
            }
            2 => {
                let length = usize::try_from(varint(&mut rest)?).map_err(|_| "a length past memory")?;
                let start = self.offset + self.at + (before - rest.len());
                skip(&mut rest, length)?;
                Value::Bytes(start..start + length)
            }
            5 => {
                skip(&mut rest, 4)?;
                Value::Fixed
            }
            other => return Err(format!("wire type {other}")),
        };
        self.at += before - rest.len();
        Ok(Field { number: key >> 3, value })
    }
}

impl Iterator for Fields<'_> {
    type Item = Result<Field, String>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.at >= self.bytes.len() {
            return None;
        }
        let field = self.next_field();
        if field.is_err() {
            // A broken message ends the walk.
            self.at = self.bytes.len();
        }
        Some(field)
    }
}

/// The varint at the front of `rest`, taken off it.
fn varint(rest: &mut &[u8]) -> Result<u64, String> {
    let mut value = 0u64;
    for shift in (0..64).step_by(7) {
        let (&byte, tail) = rest.split_first().ok_or("the file ends inside a number")?;
        *rest = tail;
        value |= u64::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return Ok(value);
        }
    }
    Err("a number longer than ten bytes".into())
}

/// `length` bytes taken off the front of `rest`.
fn skip(rest: &mut &[u8], length: usize) -> Result<(), String> {
    *rest = rest.get(length..).ok_or("the file ends inside a field")?;
    Ok(())
}

/// Writing the little that the tests need: a model of initializers.
#[cfg(test)]
pub(crate) mod write {
    fn varint(mut value: u64, out: &mut Vec<u8>) {
        while value >= 0x80 {
            out.push((value as u8 & 0x7f) | 0x80);
            value >>= 7;
        }
        out.push(value as u8);
    }

    fn bytes(number: u64, value: &[u8], out: &mut Vec<u8>) {
        varint(number << 3 | 2, out);
        varint(value.len() as u64, out);
        out.extend_from_slice(value);
    }

    /// A `TensorProto` of f32s, raw or listed in `float_data`.
    pub(crate) fn tensor(name: &str, values: &[f32], raw: bool) -> Vec<u8> {
        let mut out = Vec::new();
        varint(1 << 3, &mut out);
        varint(values.len() as u64, &mut out);
        varint(2 << 3, &mut out);
        varint(super::FLOAT, &mut out);
        let data: Vec<u8> = values.iter().flat_map(|value| value.to_le_bytes()).collect();
        bytes(8, name.as_bytes(), &mut out);
        bytes(if raw { 9 } else { 4 }, &data, &mut out);
        out
    }

    /// A `ModelProto` whose graph holds `tensors`, with an IR version and a
    /// graph name around them as a real file has.
    pub(crate) fn model(tensors: &[Vec<u8>]) -> Vec<u8> {
        let mut graph = Vec::new();
        bytes(2, b"main", &mut graph);
        for tensor in tensors {
            bytes(5, tensor, &mut graph);
        }
        let mut out = Vec::new();
        varint(1 << 3, &mut out);
        varint(8, &mut out);
        bytes(7, &graph, &mut out);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_each_weight_where_it_lies() {
        let model = write::model(&[write::tensor("w", &[1.0, -2.0], true), write::tensor("b", &[0.5], false)]);
        let found = initializers(&model).expect("read");
        assert_eq!(found.len(), 2);
        assert_eq!((found[0].name.as_str(), found[0].dims.as_slice(), found[0].raw), ("w", &[2][..], true));
        assert_eq!((found[1].name.as_str(), found[1].data_type, found[1].raw), ("b", FLOAT, false));
        let w: Vec<f32> =
            model[found[0].data.clone()].as_chunks::<4>().0.iter().map(|&bytes| f32::from_le_bytes(bytes)).collect();
        assert_eq!(w, [1.0, -2.0]);
        assert_eq!(&model[found[1].data.clone()], &0.5f32.to_le_bytes());
    }

    #[test]
    fn a_cut_file_is_refused() {
        let model = write::model(&[write::tensor("w", &[1.0, -2.0], true)]);
        assert!(initializers(&model[..model.len() - 3]).is_err());
        assert!(initializers(b"not a model at all").is_err());
    }

    #[test]
    fn the_real_files_hold_their_weights_raw() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("models");
        let bytes = std::fs::read(dir.join(crate::FILES[0].0)).expect("the model");
        let found = initializers(&bytes).expect("read");
        assert_eq!(found.len(), 101, "34 convolutions' weights and biases, 33 PReLUs");
        assert!(found.iter().all(|tensor| tensor.data_type == FLOAT && !tensor.data.is_empty()));
        let values: usize = found.iter().map(|tensor| tensor.data.len() / 4).sum();
        assert!(values > 1_000_000, "about 1.2 M weights: {values}");
    }
}
