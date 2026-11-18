//! Texture data: decoding, mipmaps and upload. Every texture is uncompressed
//! RGBA8 with a full mip chain.

use std::fmt;

use crate::{linear_to_srgb_byte, srgb_to_linear};

/// Why a texture could not be made.
#[derive(Debug)]
pub struct TextureError(pub String);

impl fmt::Display for TextureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for TextureError {}

/// Tightly packed RGBA8 pixels, top row first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pixels {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Pixels {
    /// A single-colour image.
    pub fn solid(width: u32, height: u32, rgba: [u8; 4]) -> Self {
        Self {
            width,
            height,
            rgba: rgba.repeat((width * height) as usize),
        }
    }

    /// Decode PNG, JPEG or WebP bytes, applying any EXIF orientation.
    pub fn decode(bytes: &[u8]) -> Result<Self, TextureError> {
        use image::ImageDecoder;
        let reader = image::ImageReader::new(std::io::Cursor::new(bytes))
            .with_guessed_format()
            .map_err(|err| TextureError(format!("unreadable image: {err}")))?;
        let mut decoder = reader
            .into_decoder()
            .map_err(|err| TextureError(format!("undecodable image: {err}")))?;
        let orientation = decoder
            .orientation()
            .unwrap_or(image::metadata::Orientation::NoTransforms);
        let mut image = image::DynamicImage::from_decoder(decoder)
            .map_err(|err| TextureError(format!("undecodable image: {err}")))?;
        image.apply_orientation(orientation);
        let rgba = image.into_rgba8();
        Ok(Self {
            width: rgba.width(),
            height: rgba.height(),
            rgba: rgba.into_raw(),
        })
    }
}

/// Number of mip levels of a full chain.
pub fn mip_level_count(width: u32, height: u32) -> u32 {
    32 - width.max(height).max(1).leading_zeros()
}

/// Bytes of GPU memory an RGBA8 texture with a full mip chain takes.
pub fn rgba8_bytes_with_mips(width: u32, height: u32) -> u64 {
    let (mut w, mut h) = (width.max(1), height.max(1));
    let mut total = 0;
    loop {
        total += u64::from(w) * u64::from(h) * 4;
        if w == 1 && h == 1 {
            return total;
        }
        w = (w / 2).max(1);
        h = (h / 2).max(1);
    }
}

/// The next mip level: a 2×2 box filter. For colour (`srgb`) data the average
/// is taken in linear light, as the GPU does for an sRGB texture.
pub fn downsample(src: &Pixels, srgb: bool) -> Pixels {
    let width = (src.width / 2).max(1);
    let height = (src.height / 2).max(1);
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    let texel = |x: u32, y: u32, c: usize| {
        let x = x.min(src.width - 1);
        let y = y.min(src.height - 1);
        src.rgba[((y * src.width + x) * 4) as usize + c]
    };
    for y in 0..height {
        for x in 0..width {
            for c in 0..4 {
                let taps = [
                    texel(x * 2, y * 2, c),
                    texel(x * 2 + 1, y * 2, c),
                    texel(x * 2, y * 2 + 1, c),
                    texel(x * 2 + 1, y * 2 + 1, c),
                ];
                let value = if srgb && c < 3 {
                    linear_to_srgb_byte(taps.iter().map(|t| srgb_to_linear(*t)).sum::<f32>() / 4.0)
                } else {
                    ((taps.iter().map(|t| u32::from(*t)).sum::<u32>() + 2) / 4) as u8
                };
                rgba.push(value);
            }
        }
    }
    Pixels {
        width,
        height,
        rgba,
    }
}

/// Every mip level, largest first.
pub fn mip_chain(base: Pixels, srgb: bool) -> Vec<Pixels> {
    let mut chain = vec![base];
    while let Some(last) = chain.last()
        && (last.width > 1 || last.height > 1)
    {
        let next = downsample(last, srgb);
        chain.push(next);
    }
    chain
}

/// A texture on the GPU and what it costs.
pub struct GpuTexture {
    pub view: wgpu::TextureView,
    pub bytes: u64,
    // Keeps the texture alive for as long as the view is used.
    _texture: wgpu::Texture,
}

/// Upload a mip chain as an RGBA8 texture (`srgb` picks the sRGB format, so
/// sampling returns linear values).
pub fn upload(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    chain: &[Pixels],
    srgb: bool,
) -> Result<GpuTexture, TextureError> {
    let base = chain
        .first()
        .ok_or_else(|| TextureError(format!("{label}: empty mip chain")))?;
    let format = if srgb {
        wgpu::TextureFormat::Rgba8UnormSrgb
    } else {
        wgpu::TextureFormat::Rgba8Unorm
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: base.width,
            height: base.height,
            depth_or_array_layers: 1,
        },
        mip_level_count: chain.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let mut bytes = 0;
    for (level, pixels) in chain.iter().enumerate() {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: level as u32,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &pixels.rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(pixels.width * 4),
                rows_per_image: Some(pixels.height),
            },
            wgpu::Extent3d {
                width: pixels.width,
                height: pixels.height,
                depth_or_array_layers: 1,
            },
        );
        bytes += pixels.rgba.len() as u64;
    }
    Ok(GpuTexture {
        view: texture.create_view(&wgpu::TextureViewDescriptor::default()),
        bytes,
        _texture: texture,
    })
}

/// The plaster colour map blended toward a flat base, as
/// `createBlendedPlasterColor` does on a 2D canvas: `influence` plaster over
/// `1 - influence` base, in sRGB-encoded bytes.
pub fn blend_toward(pixels: &mut Pixels, base: [u8; 3], influence: f32) {
    for texel in pixels.rgba.as_chunks_mut::<4>().0 {
        for (channel, base) in texel.iter_mut().zip(base) {
            let mixed = f32::from(*channel) * influence + f32::from(base) * (1.0 - influence);
            *channel = mixed.round() as u8;
        }
        texel[3] = 255;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mip_counts_and_sizes() {
        assert_eq!(mip_level_count(1024, 1024), 11);
        assert_eq!(mip_level_count(205, 256), 9);
        assert_eq!(mip_level_count(1, 1), 1);
        // 1024² RGBA8 with mips: 4/3 of 4 MiB, plus the 1×1 tail.
        assert_eq!(rgba8_bytes_with_mips(1024, 1024), 5_592_404);
        assert_eq!(rgba8_bytes_with_mips(2, 1), 12);
    }

    #[test]
    fn chain_ends_at_one_texel() {
        let chain = mip_chain(Pixels::solid(205, 256, [10, 20, 30, 255]), true);
        assert_eq!(chain.len() as u32, mip_level_count(205, 256));
        let last = &chain[chain.len() - 1];
        assert_eq!((last.width, last.height), (1, 1));
        assert_eq!(last.rgba, [10, 20, 30, 255]);
        let total: u64 = chain.iter().map(|p| p.rgba.len() as u64).sum();
        assert_eq!(total, rgba8_bytes_with_mips(205, 256));
    }

    #[test]
    fn colour_mips_average_in_linear_light() {
        // Black and white average to linear 0.5, which is sRGB 188, not 128.
        let mut p = Pixels::solid(2, 2, [0, 0, 0, 255]);
        p.rgba[..4].copy_from_slice(&[255, 255, 255, 255]);
        p.rgba[12..].copy_from_slice(&[255, 255, 255, 255]);
        assert_eq!(downsample(&p, true).rgba, [188, 188, 188, 255]);
        assert_eq!(downsample(&p, false).rgba, [128, 128, 128, 255]);
    }

    #[test]
    fn plaster_blend_keeps_a_fifth_of_the_map() {
        let mut p = Pixels::solid(1, 1, [100, 200, 0, 7]);
        blend_toward(&mut p, [0xeb, 0xe8, 0xe1], 0.2);
        // 100*0.2 + 235*0.8 = 208; 200*0.2 + 232*0.8 = 225.6; 0 + 225*0.8 = 180.
        assert_eq!(p.rgba, [208, 226, 180, 255]);
    }
}
