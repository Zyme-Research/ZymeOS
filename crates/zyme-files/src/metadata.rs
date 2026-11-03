//! What a picture carries inside it: the text a program wrote into the file
//! beside the pixels. Image generators put their recipe there, so the
//! inspector can say how a picture was made without any record of ours.
//!
//! Two recipes are read into labelled fields:
//!
//! - ComfyUI's `prompt` text chunk: the graph it ran, as JSON, one node per
//!   id. Its prompt texts (CLIPTextEncode-style nodes, negative when a
//!   sampler takes them as `negative`), the sampler's seed, steps, CFG,
//!   sampler and scheduler, and the checkpoint, LoRA and VAE loaders' names.
//! - AUTOMATIC1111's `parameters` (a PNG text chunk, or the EXIF user comment
//!   of a JPEG): the prompt, `Negative prompt: …`, then one line of
//!   `Key: value, …` settings.
//!
//! Everything found is also listed raw, key and text: PNG `tEXt`, `zTXt`
//! and `iTXt` chunks, and a JPEG's (or PNG's `eXIf`) EXIF text fields, XMP
//! packet and comment. So ComfyUI's `workflow` can be copied whole and
//! dropped back into it.
//!
//! Only the file's head is read: a PNG up to its pixels, a JPEG up to its
//! scan. Anything else, or a file that can't be read, carries nothing.

use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Seek};
use std::path::Path;

use serde_json::{Map, Value};

/// One labelled value.
#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    pub label: String,
    pub value: String,
}

impl Field {
    fn new(label: impl Into<String>, value: impl Into<String>) -> Self {
        Field { label: label.into(), value: value.into() }
    }
}

/// A run of fields under a heading: "COMFYUI", "A1111" or "RAW".
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub heading: String,
    pub fields: Vec<Field>,
}

/// The heading of the fields as the file has them.
pub const RAW: &str = "RAW";

/// What the picture at `path` carries: the recipes understood, then
/// everything raw. Empty when it carries nothing, or isn't a PNG or JPEG.
pub fn read(path: &Path) -> Vec<Group> {
    let Ok(file) = File::open(path) else { return Vec::new() };
    let mut file = BufReader::new(file);
    let raw = match file.fill_buf() {
        Ok(head) if head.starts_with(b"\x89PNG\r\n\x1a\n") => png_fields(file),
        Ok([0xFF, 0xD8, ..]) => jpeg_fields(file).unwrap_or_default(),
        _ => Vec::new(),
    };
    groups(raw)
}

/// The recipes found among `raw`, then `raw` itself.
fn groups(raw: Vec<Field>) -> Vec<Group> {
    if raw.is_empty() {
        return Vec::new();
    }
    let find = |key: &str| raw.iter().find(|field| field.label == key).map(|field| field.value.as_str());
    let mut groups = Vec::new();
    let comfy = find("prompt").map(comfyui).unwrap_or_default();
    if !comfy.is_empty() {
        groups.push(Group { heading: "COMFYUI".to_owned(), fields: comfy });
    }
    let a1111 = find("parameters").or_else(|| find("UserComment")).map(a1111).unwrap_or_default();
    if !a1111.is_empty() {
        groups.push(Group { heading: "A1111".to_owned(), fields: a1111 });
    }
    groups.push(Group { heading: RAW.to_owned(), fields: raw });
    groups
}

/// A PNG's text chunks, and the EXIF of its `eXIf` chunk.
fn png_fields(file: impl BufRead + Seek) -> Vec<Field> {
    let Ok(reader) = png::Decoder::new(file).read_info() else { return Vec::new() };
    let info = reader.info();
    let mut fields: Vec<Field> =
        info.uncompressed_latin1_text.iter().map(|chunk| Field::new(&chunk.keyword, &chunk.text)).collect();
    fields.extend(
        info.compressed_latin1_text.iter().filter_map(|chunk| Some(Field::new(&chunk.keyword, chunk.get_text().ok()?))),
    );
    fields.extend(info.utf8_text.iter().filter_map(|chunk| Some(Field::new(&chunk.keyword, chunk.get_text().ok()?))));
    if let Some(exif) = &info.exif_metadata {
        fields.extend(exif_fields(exif));
    }
    fields.retain(|field| !field.value.trim().is_empty());
    fields
}

/// The APP1 segment that holds EXIF starts so, then a TIFF header.
const EXIF_HEAD: &[u8] = b"Exif\0\0";
/// And the one holding XMP.
const XMP_HEAD: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";

/// A JPEG's EXIF text fields, XMP packet and comments, from the segments
/// before its scan.
fn jpeg_fields(mut file: impl Read + Seek) -> io::Result<Vec<Field>> {
    let mut fields = Vec::new();
    let mut marker = [0u8; 2];
    file.read_exact(&mut marker)?;
    loop {
        file.read_exact(&mut marker)?;
        if marker[0] != 0xFF {
            break;
        }
        match marker[1] {
            // Fill bytes, and markers that carry no length.
            0xFF => {
                file.seek_relative(-1)?;
                continue;
            }
            0x01 | 0xD0..=0xD7 => continue,
            // The scan, or the end: nothing more before the pixels.
            0xDA | 0xD9 => break,
            _ => {}
        }
        let mut length = [0u8; 2];
        file.read_exact(&mut length)?;
        let Some(length) = usize::from(u16::from_be_bytes(length)).checked_sub(2) else { break };
        if matches!(marker[1], 0xE1 | 0xFE) {
            let mut data = vec![0; length];
            file.read_exact(&mut data)?;
            if marker[1] == 0xFE {
                fields.push(Field::new("Comment", String::from_utf8_lossy(&data).trim_end_matches('\0')));
            } else if let Some(tiff) = data.strip_prefix(EXIF_HEAD) {
                fields.extend(exif_fields(tiff));
            } else if let Some(xmp) = data.strip_prefix(XMP_HEAD) {
                fields.push(Field::new("XMP", String::from_utf8_lossy(xmp).trim_end_matches('\0')));
            }
        } else {
            file.seek_relative(length as i64)?;
        }
    }
    fields.retain(|field| !field.value.trim().is_empty());
    Ok(fields)
}

/// The EXIF fields shown: those a person or a program writes words into,
/// not the camera's numbers.
const EXIF_TEXT: [(u16, &str); 8] = [
    (0x010E, "ImageDescription"),
    (0x010F, "Make"),
    (0x0110, "Model"),
    (0x0131, "Software"),
    (0x013B, "Artist"),
    (0x8298, "Copyright"),
    (0x9003, "DateTimeOriginal"),
    (0x9286, "UserComment"),
];
/// Where IFD0 points to the EXIF IFD, which holds the last two.
const EXIF_IFD: u16 = 0x8769;

/// A TIFF block's byte order.
#[derive(Clone, Copy, PartialEq)]
enum Order {
    Little,
    Big,
}

/// The TIFF block EXIF is, read only as far as the fields shown.
struct Tiff<'a> {
    bytes: &'a [u8],
    order: Order,
}

impl Tiff<'_> {
    fn u16(&self, at: usize) -> Option<u16> {
        let two = self.bytes.get(at..at + 2)?.try_into().ok()?;
        Some(if self.order == Order::Little { u16::from_le_bytes(two) } else { u16::from_be_bytes(two) })
    }

    fn u32(&self, at: usize) -> Option<u32> {
        let four = self.bytes.get(at..at + 4)?.try_into().ok()?;
        Some(if self.order == Order::Little { u32::from_le_bytes(four) } else { u32::from_be_bytes(four) })
    }

    /// The IFD at `at`: each entry's tag and its bytes, for the text types
    /// (ASCII and UNDEFINED) and the EXIF IFD's offset.
    fn entries(&self, at: usize) -> Vec<(u16, &[u8])> {
        let Some(count) = self.u16(at) else { return Vec::new() };
        (0..usize::from(count))
            .filter_map(|index| {
                let entry = at + 2 + index * 12;
                let (tag, kind, count) = (self.u16(entry)?, self.u16(entry + 2)?, self.u32(entry + 4)? as usize);
                let size = match kind {
                    2 | 7 => count,
                    4 => count.checked_mul(4)?,
                    _ => return None,
                };
                let start = if size <= 4 { entry + 8 } else { self.u32(entry + 8)? as usize };
                Some((tag, self.bytes.get(start..start.checked_add(size)?)?))
            })
            .collect()
    }
}

/// The text fields of an EXIF block (a TIFF header and its IFDs).
fn exif_fields(bytes: &[u8]) -> Vec<Field> {
    let order = match bytes.get(..2) {
        Some(b"II") => Order::Little,
        Some(b"MM") => Order::Big,
        _ => return Vec::new(),
    };
    let tiff = Tiff { bytes, order };
    let Some(first) = tiff.u32(4) else { return Vec::new() };
    let mut entries = tiff.entries(first as usize);
    let exif = entries.iter().find(|(tag, _)| *tag == EXIF_IFD).and_then(|(_, offset)| {
        let four: [u8; 4] = offset.get(..4)?.try_into().ok()?;
        Some(if order == Order::Little { u32::from_le_bytes(four) } else { u32::from_be_bytes(four) })
    });
    if let Some(exif) = exif {
        entries.extend(tiff.entries(exif as usize));
    }
    EXIF_TEXT
        .iter()
        .filter_map(|(tag, name)| {
            let (_, bytes) = entries.iter().find(|(found, _)| found == tag)?;
            let text = if *tag == 0x9286 { user_comment(bytes, order) } else { ascii(bytes) };
            Some(Field::new(*name, text))
        })
        .collect()
}

/// An ASCII field, to its first NUL.
fn ascii(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&byte| byte == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).trim().to_owned()
}

/// EXIF's user comment: eight bytes naming its character set, then the
/// text. "UNICODE" is UTF-16, big-endian as A1111 (piexif) writes it, or the
/// block's own order: whichever its zero bytes say, as most of a prompt is
/// ASCII.
fn user_comment(bytes: &[u8], order: Order) -> String {
    let (set, text) = bytes.split_at(bytes.len().min(8));
    if set.starts_with(b"UNICODE") {
        let zeros = |parity| text.iter().skip(parity).step_by(2).filter(|&&byte| byte == 0).count();
        let big = match zeros(0).cmp(&zeros(1)) {
            std::cmp::Ordering::Greater => true,
            std::cmp::Ordering::Less => false,
            std::cmp::Ordering::Equal => order == Order::Big,
        };
        let units: Vec<u16> = text
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&two| if big { u16::from_be_bytes(two) } else { u16::from_le_bytes(two) })
            .collect();
        String::from_utf16_lossy(&units).trim_end_matches('\0').trim().to_owned()
    } else {
        ascii(text)
    }
}

/// AUTOMATIC1111's parameters: the prompt, then the negative prompt, then
/// the line of settings that starts `Steps: `, each setting its own field.
/// Nothing if there's no such line.
pub fn a1111(text: &str) -> Vec<Field> {
    let lines: Vec<&str> = text.lines().collect();
    let Some(settings) = lines.iter().rposition(|line| line.trim_start().starts_with("Steps: ")) else {
        return Vec::new();
    };
    let head = &lines[..settings];
    let negative = head.iter().position(|line| line.starts_with("Negative prompt:"));
    let (prompt, negative) = match negative {
        Some(at) => {
            let first = head[at].trim_start_matches("Negative prompt:").trim_start();
            let rest = head[at + 1..].iter().copied();
            (&head[..at], std::iter::once(first).chain(rest).collect::<Vec<_>>().join("\n"))
        }
        None => (head, String::new()),
    };
    let mut fields = Vec::new();
    let prompt = prompt.join("\n");
    if !prompt.trim().is_empty() {
        fields.push(Field::new("Prompt", prompt.trim()));
    }
    if !negative.trim().is_empty() {
        fields.push(Field::new("Negative prompt", negative.trim()));
    }
    fields.extend(settings_line(lines[settings]));
    fields
}

/// `Steps: 20, Sampler: Euler a, Lora hashes: "a: 1, b: 2"`: each key and
/// its value, a quoted value taken whole and unquoted.
fn settings_line(line: &str) -> Vec<Field> {
    let mut fields = Vec::new();
    let mut rest = line.trim();
    while let Some((key, after)) = rest.split_once(':') {
        let after = after.trim_start();
        let (value, next) = match after.strip_prefix('"') {
            Some(quoted) => {
                let end = quoted.find('"').unwrap_or(quoted.len());
                let after_quote = quoted.get(end + 1..).unwrap_or("");
                (&quoted[..end], after_quote.split_once(',').map_or("", |(_, next)| next))
            }
            None => after.split_once(',').unwrap_or((after, "")),
        };
        let (key, value) = (key.trim(), value.trim());
        if !key.is_empty() && !value.is_empty() {
            fields.push(Field::new(key, value));
        }
        rest = next.trim_start();
    }
    fields
}

/// The labels ComfyUI's fields take, in the order they're shown.
const COMFY_ORDER: [&str; 11] =
    ["Prompt", "Negative prompt", "Seed", "Steps", "CFG", "Sampler", "Scheduler", "Denoise", "Model", "LoRA", "VAE"];
/// A text encoder's prompt inputs: CLIPTextEncode's `text`, SDXL's two, Flux's.
const PROMPT_INPUTS: [&str; 5] = ["text", "text_g", "text_l", "clip_l", "t5xxl"];
/// A sampler's or scheduler's settings, by input name.
const SAMPLER_INPUTS: [(&str, &str); 7] = [
    ("seed", "Seed"),
    ("noise_seed", "Seed"),
    ("steps", "Steps"),
    ("cfg", "CFG"),
    ("sampler_name", "Sampler"),
    ("scheduler", "Scheduler"),
    ("denoise", "Denoise"),
];
/// A loader's file, by input name.
const LOADER_INPUTS: [(&str, &str); 4] =
    [("ckpt_name", "Model"), ("unet_name", "Model"), ("lora_name", "LoRA"), ("vae_name", "VAE")];

/// The node a link input (`["6", 0]`) comes from.
fn link(value: &Value) -> Option<&str> {
    value.as_array()?.first()?.as_str()
}

/// A literal input as shown: a string as is, a number as written. Links
/// (arrays) and the rest aren't.
fn literal(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

/// A node's inputs.
fn inputs(node: &Value) -> Option<&Map<String, Value>> {
    node.get("inputs")?.as_object()
}

/// ComfyUI's `prompt`: the graph it ran, walked for its prompts, sampler
/// settings and models. Nothing if it isn't such a graph.
pub fn comfyui(json: &str) -> Vec<Field> {
    let Ok(Value::Object(nodes)) = serde_json::from_str::<Value>(json) else { return Vec::new() };
    let empty = Map::new();
    let inputs = |node| inputs(node).unwrap_or(&empty);
    // The order nodes were numbered in, as near as their ids say.
    let mut ids: Vec<&String> = nodes.keys().collect();
    ids.sort_by_key(|id| (id.parse::<u64>().unwrap_or(u64::MAX), id.as_str()));
    // Which encoders samplers take as negative, and which as positive.
    let wired = |name: &str| -> Vec<&str> { nodes.values().filter_map(|node| link(inputs(node).get(name)?)).collect() };
    let (positive, negative) = (wired("positive"), wired("negative"));
    // A prompt typed into another node and wired in: that node's text.
    let resolve = |value: &Value| -> Option<String> {
        let text = match link(value) {
            Some(from) => {
                let from = inputs(nodes.get(from)?);
                ["text", "string", "value", "prompt"].iter().find_map(|key| from.get(*key)?.as_str())?
            }
            None => value.as_str()?,
        };
        Some(text.to_owned())
    };

    let mut fields: Vec<Field> = Vec::new();
    let mut add = |field: Field| {
        if !field.value.trim().is_empty() && !fields.contains(&field) {
            fields.push(field);
        }
    };
    for id in ids {
        let node = &nodes[id.as_str()];
        let class = node.get("class_type").and_then(Value::as_str).unwrap_or_default();
        let inputs = inputs(node);
        if class.contains("TextEncode") {
            let label = if negative.contains(&id.as_str()) && !positive.contains(&id.as_str()) {
                "Negative prompt"
            } else {
                "Prompt"
            };
            for key in PROMPT_INPUTS {
                if let Some(text) = inputs.get(key).and_then(resolve) {
                    add(Field::new(label, text.trim()));
                }
            }
        }
        for (key, label) in SAMPLER_INPUTS {
            if let Some(value) = inputs.get(key).and_then(literal) {
                add(Field::new(label, value));
            }
        }
        for (key, label) in LOADER_INPUTS {
            let Some(name) = inputs.get(key).and_then(Value::as_str) else { continue };
            let strength = inputs.get("strength_model").and_then(literal);
            add(Field::new(label, strength.map_or_else(|| name.to_owned(), |strength| format!("{name} · {strength}"))));
        }
    }
    fields.sort_by_key(|field| COMFY_ORDER.iter().position(|label| *label == field.label));
    fields
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("zyme-metadata-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch dir");
        dir
    }

    /// A 2×2 PNG carrying `text` chunks: (keyword, text, kind), the kind
    /// `t`, `z` or `i`.
    fn png_with(path: &Path, text: &[(&str, &str, char)]) {
        let file = File::create(path).expect("png");
        let mut encoder = png::Encoder::new(io::BufWriter::new(file), 2, 2);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        for (keyword, value, kind) in text {
            let (keyword, value) = ((*keyword).to_owned(), (*value).to_owned());
            match kind {
                'z' => encoder.add_ztxt_chunk(keyword, value),
                'i' => encoder.add_itxt_chunk(keyword, value),
                _ => encoder.add_text_chunk(keyword, value),
            }
            .expect("text chunk");
        }
        encoder.write_header().expect("header").write_image_data(&[90; 16]).expect("pixels");
    }

    const COMFY_PROMPT: &str = r#"{
        "3": {"class_type": "KSampler", "inputs": {"seed": 156680208700286, "steps": 20, "cfg": 8,
              "sampler_name": "euler", "scheduler": "normal", "denoise": 1,
              "model": ["10", 0], "positive": ["6", 0], "negative": ["7", 0], "latent_image": ["5", 0]}},
        "4": {"class_type": "CheckpointLoaderSimple", "inputs": {"ckpt_name": "v1-5-pruned-emaonly.safetensors"}},
        "5": {"class_type": "EmptyLatentImage", "inputs": {"width": 512, "height": 512, "batch_size": 1}},
        "6": {"class_type": "CLIPTextEncode", "inputs": {"text": "a bottle of red wine, ocean", "clip": ["10", 1]}},
        "7": {"class_type": "CLIPTextEncode", "inputs": {"text": ["11", 0], "clip": ["10", 1]}},
        "10": {"class_type": "LoraLoader", "inputs": {"lora_name": "glass.safetensors", "strength_model": 0.8,
               "strength_clip": 1, "model": ["4", 0], "clip": ["4", 1]}},
        "11": {"class_type": "PrimitiveString", "inputs": {"value": "text, watermark"}}
    }"#;

    const A1111_PARAMETERS: &str = "masterpiece, a lighthouse at dusk,\nwide shot\nNegative prompt: blurry, lowres\nSteps: 28, Sampler: DPM++ 2M Karras, CFG scale: 6.5, Seed: 1234567, Size: 512x768, Model hash: 6ce0161689, Model: dreamshaper_8, Lora hashes: \"glass: a1b2, wood: c3d4\", Version: v1.6.0";

    fn labelled(fields: &[Field]) -> Vec<(&str, &str)> {
        fields.iter().map(|field| (field.label.as_str(), field.value.as_str())).collect()
    }

    #[test]
    fn a_comfyui_png_shows_its_prompts_sampler_and_models() {
        let dir = scratch("comfy");
        let path = dir.join("ComfyUI_00001_.png");
        png_with(&path, &[("prompt", COMFY_PROMPT, 't'), ("workflow", r#"{"nodes": []}"#, 't')]);
        let groups = read(&path);
        assert_eq!(groups.iter().map(|group| group.heading.as_str()).collect::<Vec<_>>(), ["COMFYUI", RAW]);
        assert_eq!(
            labelled(&groups[0].fields),
            [
                ("Prompt", "a bottle of red wine, ocean"),
                ("Negative prompt", "text, watermark"),
                ("Seed", "156680208700286"),
                ("Steps", "20"),
                ("CFG", "8"),
                ("Sampler", "euler"),
                ("Scheduler", "normal"),
                ("Denoise", "1"),
                ("Model", "v1-5-pruned-emaonly.safetensors"),
                ("LoRA", "glass.safetensors · 0.8"),
            ]
        );
        assert_eq!(
            groups[1].fields.iter().map(|field| field.label.as_str()).collect::<Vec<_>>(),
            ["prompt", "workflow"],
            "the JSON itself stays copyable"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_a1111_png_shows_its_parameters() {
        let dir = scratch("a1111");
        let path = dir.join("00012-1234567.png");
        // As an iTXt chunk, as PIL writes text that isn't Latin-1.
        png_with(&path, &[("parameters", A1111_PARAMETERS, 'i')]);
        let groups = read(&path);
        assert_eq!(groups[0].heading, "A1111");
        assert_eq!(
            labelled(&groups[0].fields),
            [
                ("Prompt", "masterpiece, a lighthouse at dusk,\nwide shot"),
                ("Negative prompt", "blurry, lowres"),
                ("Steps", "28"),
                ("Sampler", "DPM++ 2M Karras"),
                ("CFG scale", "6.5"),
                ("Seed", "1234567"),
                ("Size", "512x768"),
                ("Model hash", "6ce0161689"),
                ("Model", "dreamshaper_8"),
                ("Lora hashes", "glass: a1b2, wood: c3d4"),
                ("Version", "v1.6.0"),
            ]
        );
        assert_eq!(labelled(&groups[1].fields), [("parameters", A1111_PARAMETERS)]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_plain_png_carries_nothing_and_other_text_is_raw() {
        let dir = scratch("plain");
        let plain = dir.join("plain.png");
        png_with(&plain, &[]);
        assert_eq!(read(&plain), Vec::new());
        let other = dir.join("other.png");
        png_with(&other, &[("Software", "GIMP 2.10", 't'), ("Comment", "squeezed", 'z'), ("Title", "", 't')]);
        assert_eq!(
            read(&other),
            [Group {
                heading: RAW.to_owned(),
                fields: vec![Field::new("Software", "GIMP 2.10"), Field::new("Comment", "squeezed")],
            }]
        );
        let text = dir.join("notes.png");
        std::fs::write(&text, "not a picture").expect("text");
        assert_eq!(read(&text), Vec::new());
        assert_eq!(read(&dir.join("gone.png")), Vec::new());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A tiny big-endian EXIF block: IFD0 with Software and a pointer to the
    /// EXIF IFD, which holds a UNICODE user comment.
    fn exif_block(software: &str, comment: &str) -> Vec<u8> {
        let mut software = software.as_bytes().to_vec();
        software.push(0);
        let mut comment_bytes = b"UNICODE\0".to_vec();
        comment_bytes.extend(comment.encode_utf16().flat_map(u16::to_be_bytes));
        // Header (8), IFD0 (2 + 2×12 + 4 = 30), EXIF IFD (2 + 12 + 4 = 18), then the values.
        let (ifd0, exif_ifd) = (8u32, 38u32);
        let software_at = 56u32;
        let comment_at = software_at + software.len() as u32;
        let entry = |tag: u16, kind: u16, count: u32, value: u32| {
            [tag.to_be_bytes().as_slice(), &kind.to_be_bytes(), &count.to_be_bytes(), &value.to_be_bytes()].concat()
        };
        let mut tiff = b"MM\0\x2a".to_vec();
        tiff.extend(ifd0.to_be_bytes());
        tiff.extend(2u16.to_be_bytes());
        tiff.extend(entry(0x0131, 2, software.len() as u32, software_at));
        tiff.extend(entry(EXIF_IFD, 4, 1, exif_ifd));
        tiff.extend(0u32.to_be_bytes());
        tiff.extend(1u16.to_be_bytes());
        tiff.extend(entry(0x9286, 7, comment_bytes.len() as u32, comment_at));
        tiff.extend(0u32.to_be_bytes());
        tiff.extend(software);
        tiff.extend(comment_bytes);
        tiff
    }

    /// A JPEG's head: SOI, APP1 EXIF, APP1 XMP, a comment, then the scan.
    fn jpeg_with(path: &Path, exif: &[u8]) {
        let segment = |marker: u8, body: &[u8]| {
            let length = (body.len() + 2) as u16;
            [&[0xFF, marker][..], &length.to_be_bytes(), body].concat()
        };
        let xmp = [XMP_HEAD, b"<x:xmpmeta/>".as_slice()].concat();
        let bytes = [
            &[0xFF, 0xD8][..],
            &segment(0xE0, b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0"),
            &segment(0xE1, &[EXIF_HEAD, exif].concat()),
            &segment(0xE1, &xmp),
            &segment(0xFE, b"made by hand"),
            &segment(0xDA, &[0; 10]),
            &[0x12, 0x34, 0xFF, 0xD9],
        ]
        .concat();
        std::fs::write(path, bytes).expect("jpeg");
    }

    #[test]
    fn a_jpeg_shows_its_exif_xmp_and_comment_and_an_a1111_user_comment() {
        let dir = scratch("jpeg");
        let path = dir.join("00012-1234567.jpg");
        jpeg_with(&path, &exif_block("Stable Diffusion", A1111_PARAMETERS));
        let groups = read(&path);
        assert_eq!(groups.iter().map(|group| group.heading.as_str()).collect::<Vec<_>>(), ["A1111", RAW]);
        assert_eq!(groups[0].fields[0], Field::new("Prompt", "masterpiece, a lighthouse at dusk,\nwide shot"));
        assert_eq!(
            labelled(&groups[1].fields),
            [
                ("Software", "Stable Diffusion"),
                ("UserComment", A1111_PARAMETERS),
                ("XMP", "<x:xmpmeta/>"),
                ("Comment", "made by hand"),
            ]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a1111_text_without_settings_is_not_parsed() {
        assert_eq!(a1111("just a caption"), Vec::new());
        assert_eq!(labelled(&a1111("Steps: 4, Seed: 9")), [("Steps", "4"), ("Seed", "9")]);
        assert_eq!(comfyui("not json"), Vec::new());
        assert_eq!(comfyui(r#"{"nodes": []}"#), Vec::new(), "a workflow isn't a prompt graph");
    }
}
