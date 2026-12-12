//! Signed, bounded local image export. The sandbox validates immutable bytes;
//! only the audited broker can publish them to a workspace descriptor.
use super::filesystem::{MutationError, MutationRoot, same_snapshot};
use MutationError::Rejected;
use base64::{Engine, engine::general_purpose::STANDARD};
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits};
use rustix::fs;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    io::{self, Cursor, Read, Write},
    process::Command,
    time::Duration,
};

const MAX_BYTES: usize = 512 * 1024;
pub(crate) const MAX_ORIGINAL_BYTES: usize = 8 * 1024 * 1024;
const MAX_DIMENSION: u32 = 4096;
const MAX_DECODED: u64 = 32 * 1024 * 1024;
const INVALID: &str = "Invalid, unsupported or oversized export image";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input<'a> {
    path: &'a str,
    data: Option<&'a str>,
    source_path: Option<&'a str>,
    expected_sha256: Option<&'a str>,
    nth: Option<u8>,
    #[serde(default)]
    overwrite: bool,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Metadata {
    format: String,
    width: u32,
    height: u32,
}
pub(super) struct Export {
    pub(super) path: String,
    bytes: Vec<u8>,
    overwrite: bool,
    metadata: Metadata,
    digest: String,
}
fn path_valid(path: &str) -> bool {
    !path.is_empty()
        && path.len() <= 1024
        && !path.chars().any(char::is_control)
        && path.split('/').all(|p| {
            !p.is_empty()
                && !matches!(p, "." | ".." | ".git" | ".gitignore")
                && !p.starts_with(".mcp-")
        })
}
fn extension(path: &str) -> Option<&'static str> {
    let ext = std::path::Path::new(path).extension()?.to_str()?;
    [
        ("png", "png"),
        ("jpg", "jpeg"),
        ("jpeg", "jpeg"),
        ("webp", "webp"),
    ]
    .into_iter()
    .find_map(|(suffix, format)| ext.eq_ignore_ascii_case(suffix).then_some(format))
}

fn input(raw: Option<&Value>) -> Result<Input<'_>, MutationError> {
    let raw = raw.ok_or(Rejected(INVALID))?;
    if raw
        .as_object()
        .is_none_or(|m| m.values().any(Value::is_null))
    {
        return Err(Rejected(INVALID));
    }
    Input::deserialize(raw).map_err(|_| Rejected(INVALID))
}

pub(crate) fn generated_index(
    raw: Option<&Value>,
    allowed: &dyn Fn(&str) -> bool,
) -> Result<Option<u8>, &'static str> {
    let args = input(raw).map_err(|_| INVALID)?;
    if args.data.is_some() || args.source_path.is_some() {
        return if args.nth.is_none() {
            Ok(None)
        } else {
            Err(INVALID)
        };
    }
    let nth = args.nth.unwrap_or(1);
    if !path_valid(args.path)
        || !allowed(args.path)
        || std::path::Path::new(args.path).extension().is_some() && extension(args.path).is_none()
        || args.overwrite
        || !(1..=100).contains(&nth)
    {
        return Err("Generated image export requires a new path and nth from 1 to 100");
    }
    Ok(Some(nth))
}

impl Export {
    pub(super) fn prepare(
        args: Option<&Value>,
        root: &MutationRoot,
        allowed: &dyn Fn(&str) -> bool,
        original: Option<Vec<u8>>,
    ) -> Result<Self, MutationError> {
        let a = input(args)?;
        let generated = generated_index(args, allowed).map_err(Rejected)?.is_some();
        if generated != original.is_some() {
            return Err(Rejected(INVALID));
        }
        if a.expected_sha256.is_some_and(|s| {
            s.len() != 64
                || !s
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        }) {
            return Err(Rejected("Invalid expected image SHA-256"));
        }
        let format = extension(a.path);
        if !generated && format != Some("png") {
            return Err(Rejected(INVALID));
        }
        if !path_valid(a.path) || !allowed(a.path) {
            return Err(Rejected("Export path denied"));
        }
        let bytes = match (a.data, a.source_path, original) {
            (None, None, Some(bytes)) => bytes,
            (Some(data), None, None) => {
                if data.is_empty() || data.len() > MAX_BYTES.div_ceil(3) * 4 {
                    return Err(Rejected(INVALID));
                }
                STANDARD.decode(data).map_err(|_| Rejected(INVALID))?
            }
            (None, Some(source), None) => {
                if !path_valid(source) || !allowed(source) || source == a.path {
                    return Err(Rejected("Export source denied"));
                }
                let (file, before) = root.open_read_regular(source).map_err(Rejected)?;
                let size = usize::try_from(before.st_size).map_err(|_| Rejected(INVALID))?;
                if size == 0 || size > MAX_BYTES {
                    return Err(Rejected(INVALID));
                }
                let mut bytes = Vec::with_capacity(size);
                (&file)
                    .take(MAX_BYTES as u64 + 1)
                    .read_to_end(&mut bytes)
                    .map_err(|_| Rejected(INVALID))?;
                let after = fs::fstat(&file).map_err(|_| Rejected(INVALID))?;
                if bytes.len() != size || !same_snapshot(&before, &after) || after.st_nlink != 1 {
                    return Err(Rejected("Export source changed"));
                }
                bytes
            }
            _ => return Err(Rejected(INVALID)),
        };
        let max = if generated {
            MAX_ORIGINAL_BYTES
        } else {
            MAX_BYTES
        };
        if bytes.is_empty() || bytes.len() > max {
            return Err(Rejected(INVALID));
        }
        let digest = format!("{:x}", Sha256::digest(&bytes));
        if a.expected_sha256.is_some_and(|expected| expected != digest) {
            return Err(Rejected("Image SHA-256 mismatch"));
        }
        let mut command = Command::new("/proc/self/exe");
        command
            .env_clear()
            .current_dir("/")
            .arg("--image-export-worker");
        let (status, out, err) = crate::linux_command::capture_with_input(
            &mut command,
            &bytes,
            1024,
            Duration::from_secs(4),
        )
        .map_err(|_| Rejected(INVALID))?;
        if !status.success() || !err.is_empty() {
            return Err(Rejected(INVALID));
        }
        let metadata: Metadata = serde_json::from_slice(&out).map_err(|_| Rejected(INVALID))?;
        if format.is_some_and(|format| metadata.format != format)
            || !dimensions(metadata.width, metadata.height)
        {
            return Err(Rejected(INVALID));
        }
        let path = if format.is_some() {
            a.path.to_owned()
        } else {
            let ext = match metadata.format.as_str() {
                "png" => "png",
                "jpeg" => "jpg",
                "webp" => "webp",
                _ => return Err(Rejected(INVALID)),
            };
            format!("{}.{ext}", a.path)
        };
        if !path_valid(&path) || !allowed(&path) {
            return Err(Rejected("Export path denied"));
        }
        Ok(Self {
            path,
            bytes,
            overwrite: a.overwrite,
            metadata,
            digest,
        })
    }
    pub(super) fn publish(
        self,
        root: &MutationRoot,
        stage: &mut super::write::RecordStage<'_>,
    ) -> Result<Value, MutationError> {
        super::write::publish_image(root, &self.path, &self.bytes, self.overwrite, stage)?;
        Ok(
            json!({"path":self.path,"format":self.metadata.format,"width":self.metadata.width,"height":self.metadata.height,
            "bytes":self.bytes.len(),"sha256":self.digest}),
        )
    }
}
fn dimensions(w: u32, h: u32) -> bool {
    w > 0
        && h > 0
        && w <= MAX_DIMENSION
        && h <= MAX_DIMENSION
        && u64::from(w) * u64::from(h) <= 4 * 1024 * 1024
}
// Strict static PNG subset. The pinned image pixel decoder can stop once the
// advertised rows are produced, without requiring a complete zlib stream.
// Use its public bounded ICC-profile decoding API on a private synthetic PNG
// envelope to independently validate the complete zlib stream. No codec or
// direct transitive dependency is added. Never export the synthetic envelope.
fn crc32(bytes: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (i, cell) in table.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 {
                (c >> 1) ^ 0xedb88320
            } else {
                c >> 1
            };
        }
        *cell = c;
    }
    bytes.iter().fold(!0u32, |c, &b| {
        table[((c ^ u32::from(b)) & 255) as usize] ^ (c >> 8)
    }) ^ !0u32
}
fn chunk(dst: &mut Vec<u8>, kind: &[u8; 4], bytes: &[u8]) {
    dst.extend_from_slice(&(bytes.len() as u32).to_be_bytes());
    let start = dst.len();
    dst.extend_from_slice(kind);
    dst.extend_from_slice(bytes);
    dst.extend_from_slice(&crc32(&dst[start..]).to_be_bytes());
}
fn inflate_complete(compressed: &[u8], expected: usize) -> Result<Option<Vec<u8>>, &'static str> {
    let mut capsule = Vec::with_capacity(compressed.len() + 128);
    capsule.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    chunk(
        &mut capsule,
        b"IHDR",
        &[0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0, 0],
    );
    let mut profile = Vec::with_capacity(compressed.len() + 8);
    profile.extend_from_slice(b"verify\0\0");
    profile.extend_from_slice(compressed);
    chunk(&mut capsule, b"iCCP", &profile);
    chunk(
        &mut capsule,
        b"IDAT",
        &[120, 156, 99, 96, 96, 96, 0, 0, 0, 4, 0, 1],
    );
    chunk(&mut capsule, b"IEND", &[]);
    let mut limits = Limits::default();
    limits.max_image_width = Some(1);
    limits.max_image_height = Some(1);
    limits.max_alloc = Some((expected + 2 * MAX_ORIGINAL_BYTES + 65536) as u64);
    let mut decoder = image::codecs::png::PngDecoder::with_limits(Cursor::new(&capsule), limits)
        .map_err(|_| INVALID)?;
    // png's ICC parser intentionally suppresses malformed profile errors;
    // only an actual returned profile counts as successful validation.
    decoder.icc_profile().map_err(|_| INVALID)
}
fn adler32(bytes: &[u8]) -> u32 {
    let mut a = 1u32;
    let mut b = 0u32;
    for &byte in bytes {
        a = (a + u32::from(byte)) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}
fn png(data: &[u8]) -> Result<(u32, u32), &'static str> {
    if !data.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err(INVALID);
    }
    super::image_view::validate_png_structure(data)?;
    let ihdr = data.get(16..29).ok_or(INVALID)?;
    let width = u32::from_be_bytes(ihdr[..4].try_into().map_err(|_| INVALID)?);
    let height = u32::from_be_bytes(ihdr[4..8].try_into().map_err(|_| INVALID)?);
    if !dimensions(width, height) || ihdr[10..] != [0, 0, 0] {
        return Err(INVALID);
    }
    let depth = usize::from(ihdr[8]);
    let color = ihdr[9];
    let channels = match (color, depth) {
        (0, 1 | 2 | 4 | 8 | 16) | (3, 1 | 2 | 4 | 8) => 1,
        (2, 8 | 16) => 3,
        (4, 8 | 16) => 2,
        (6, 8 | 16) => 4,
        _ => return Err(INVALID),
    };
    // Dimensions and legal sample sizes above bound every calculation.
    let width_usize = usize::try_from(width).map_err(|_| INVALID)?;
    let stride = width_usize
        .checked_mul(channels * depth)
        .ok_or(INVALID)?
        .div_ceil(8)
        + 1;
    let expected = stride
        .checked_mul(usize::try_from(height).map_err(|_| INVALID)?)
        .ok_or(INVALID)?;
    if u64::try_from(expected).map_err(|_| INVALID)? > MAX_DECODED + u64::from(height) {
        return Err(INVALID);
    }
    let mut palette_entries = 0usize;
    let mut compressed = Vec::with_capacity(data.len());
    let mut seen = 0u8;
    let mut in_idat = false;
    let mut i = 33usize;
    while let Some(header) = data.get(i..i + 8) {
        let n = u32::from_be_bytes(header[..4].try_into().map_err(|_| INVALID)?) as usize;
        let payload = data.get(i + 8..i + 8 + n).ok_or(INVALID)?;
        let kind = &header[4..];
        if kind == b"IDAT" {
            if color == 3 && palette_entries == 0 {
                return Err(INVALID);
            }
            in_idat = true;
            compressed.extend_from_slice(payload);
        } else if kind == b"IEND" {
            if !in_idat || n != 0 {
                return Err(INVALID);
            }
            break;
        } else {
            if in_idat {
                return Err(INVALID);
            }
            let bit = match kind {
                b"PLTE"
                    if color == 3 && n > 0 && n.is_multiple_of(3) && n / 3 <= (1usize << depth) =>
                {
                    palette_entries = n / 3;
                    16
                }
                b"tRNS" if color == 3 && palette_entries > 0 && n > 0 && n <= palette_entries => 32,
                b"tRNS"
                    if matches!(color, 0 | 2)
                        && n == channels * 2
                        && payload.as_chunks::<2>().0.iter().all(|s| {
                            let sample = usize::from(u16::from_be_bytes(*s));
                            sample < (1usize << depth)
                        }) =>
                {
                    32
                }
                b"sRGB" if palette_entries == 0 && n == 1 && payload[0] <= 3 => 1,
                b"gAMA" if palette_entries == 0 && n == 4 && payload != [0, 0, 0, 0] => 2,
                b"pHYs" if n == 9 && payload[8] <= 1 => 4,
                b"cHRM"
                    if palette_entries == 0
                        && n == 32
                        && payload
                            .as_chunks::<4>()
                            .0
                            .iter()
                            .all(|x| u32::from_be_bytes([x[0], x[1], x[2], x[3]]) <= 100000) =>
                {
                    8
                }
                _ => return Err(INVALID),
            };
            if seen & bit != 0 {
                return Err(INVALID);
            }
            seen |= bit;
        }
        i = i.checked_add(12 + n).ok_or(INVALID)?;
    }
    if compressed.len() < 6 {
        return Err(INVALID);
    }
    let mut decoded = inflate_complete(&compressed, expected)?.ok_or(INVALID)?;
    if decoded.len() != expected
        || decoded.chunks_exact(stride).any(|row| row[0] > 4)
        || compressed[compressed.len() - 4..] != adler32(&decoded).to_be_bytes()
    {
        return Err(INVALID);
    }
    if color == 3 {
        validate_indices(&mut decoded, stride, width_usize, depth, palette_entries)?;
    }
    drop(decoded);
    // fdeflate accepts a complete stream followed by unused bytes. A strict
    // stream must stop exactly at its checksum, so the one-byte-shortened
    // stream must not return a profile at all.
    if inflate_complete(&compressed[..compressed.len() - 1], expected)?.is_some() {
        return Err(INVALID);
    }
    Ok((width, height))
}
// Indexed PNG has a one-byte filter pixel regardless of packed sample depth.
// Unfilter in-place with one previous-row slice; reject invalid palette indices
// even if a downstream decoder would substitute a default color.
fn validate_indices(
    data: &mut [u8],
    stride: usize,
    width: usize,
    depth: usize,
    entries: usize,
) -> Result<(), &'static str> {
    let mut remaining = data;
    let mut previous: &[u8] = &[];
    while !remaining.is_empty() {
        let (row, rest) = remaining.split_at_mut_checked(stride).ok_or(INVALID)?;
        let (filter, pixels) = row.split_first_mut().ok_or(INVALID)?;
        let mut left = 0u8;
        let mut upper_left = 0u8;
        for (i, byte) in pixels.iter_mut().enumerate() {
            let up = previous.get(i).copied().unwrap_or(0);
            let delta = match *filter {
                0 => 0,
                1 => left,
                2 => up,
                3 => ((u16::from(left) + u16::from(up)) / 2) as u8,
                4 => paeth(left, up, upper_left),
                _ => return Err(INVALID),
            };
            *byte = byte.wrapping_add(delta);
            left = *byte;
            upper_left = up;
        }
        let samples = 8 / depth;
        let mask = (1usize << depth) - 1;
        for index in 0..width {
            let byte = usize::from(*pixels.get(index / samples).ok_or(INVALID)?);
            let shift = 8 - depth * (index % samples + 1);
            if ((byte >> shift) & mask) >= entries {
                return Err(INVALID);
            }
        }
        previous = pixels;
        remaining = rest;
    }
    Ok(())
}

fn paeth(left: u8, up: u8, upper_left: u8) -> u8 {
    let a = i32::from(left);
    let b = i32::from(up);
    let c = i32::from(upper_left);
    let p = a + b - c;
    let (pa, pb, pc) = ((p - a).abs(), (p - b).abs(), (p - c).abs());
    if pa <= pb && pa <= pc {
        left
    } else if pb <= pc {
        up
    } else {
        upper_left
    }
}

fn validate(data: &[u8]) -> Result<Metadata, &'static str> {
    if data.is_empty() || data.len() > MAX_ORIGINAL_BYTES {
        return Err(INVALID);
    }
    let format = image::guess_format(data).map_err(|_| INVALID)?;
    let (label, expected) = match format {
        ImageFormat::Png => ("png", Some(png(data)?)),
        ImageFormat::Jpeg if data.ends_with(&[0xff, 0xd9]) => ("jpeg", None),
        ImageFormat::WebP
            if data.get(4..8).is_some_and(|size| {
                let mut length = [0; 4];
                length.copy_from_slice(size);
                u32::from_le_bytes(length) as usize + 8 == data.len()
            }) =>
        {
            ("webp", None)
        }
        _ => return Err(INVALID),
    };
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_DIMENSION);
    limits.max_image_height = Some(MAX_DIMENSION);
    limits.max_alloc = Some(48 * 1024 * 1024);
    let mut reader = ImageReader::with_format(Cursor::new(data), format);
    reader.limits(limits);
    let decoder = reader.into_decoder().map_err(|_| INVALID)?;
    let (width, height) = decoder.dimensions();
    if expected.is_some_and(|expected| (width, height) != expected)
        || !dimensions(width, height)
        || decoder.total_bytes() > MAX_DECODED
    {
        return Err(INVALID);
    }
    DynamicImage::from_decoder(decoder).map_err(|_| INVALID)?;
    Ok(Metadata {
        format: label.into(),
        width,
        height,
    })
}

pub(crate) fn worker() -> Result<(), &'static str> {
    use rustix::process::Resource;
    super::image_view::limit(Resource::As, 128 * 1024 * 1024)?;
    super::image_view::limit(Resource::Cpu, 2)?;
    super::image_view::limit(Resource::Core, 0)?;
    let mut bytes = Vec::new();
    io::stdin()
        .take(MAX_ORIGINAL_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| INVALID)?;
    let metadata = validate(&bytes)?;
    let mut out = io::stdout().lock();
    serde_json::to_writer(&mut out, &metadata).map_err(|_| INVALID)?;
    out.flush().map_err(|_| INVALID)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn allowed_formats_and_framing() {
        for image in [
            DynamicImage::new_rgb8(8, 6),
            DynamicImage::new_rgba8(32, 32),
        ] {
            let mut data = Cursor::new(Vec::new());
            image.write_to(&mut data, ImageFormat::Png).unwrap();
            let mut bytes = data.into_inner();
            let meta = validate(&bytes).unwrap();
            assert_eq!(meta.format, "png");
            assert_eq!((meta.width, meta.height), (image.width(), image.height()));
            bytes.push(0);
            assert!(validate(&bytes).is_err());
            bytes.truncate(bytes.len() - 3);
            assert!(validate(&bytes).is_err());
        }
        for format in [ImageFormat::Jpeg, ImageFormat::WebP] {
            let mut data = Cursor::new(Vec::new());
            DynamicImage::new_rgb8(8, 6)
                .write_to(&mut data, format)
                .unwrap();
            let metadata = validate(data.get_ref()).unwrap();
            assert_eq!((metadata.width, metadata.height), (8, 6));
            data.get_mut().push(0);
            assert!(validate(data.get_ref()).is_err());
        }
        assert!(validate(&vec![0; MAX_BYTES + 1]).is_err());
        assert!(!dimensions(4096, 4096));
    }
    #[test]
    fn strict_paths_and_extensions() {
        for path in [
            "../a.png",
            "/a.png",
            "a//b.png",
            ".git/a.png",
            ".mcp-stage-x.png",
        ] {
            assert!(!path_valid(path));
        }
        assert!(path_valid("images/a.PNG"));
        assert_eq!(extension("images/a.PNG"), Some("png"));
        assert_eq!(extension("x.gif"), None);
        assert_eq!(extension("x.jpg"), Some("jpeg"));
        assert_eq!(extension("x.JPEG"), Some("jpeg"));
        assert_eq!(extension("x.webp"), Some("webp"));
    }
    #[test]
    fn complete_zlib_required_even_with_valid_chunk_crc() {
        let compressed = [120, 156, 99, 96, 96, 96, 0, 0, 0, 4, 0, 1];
        assert_eq!(inflate_complete(&compressed, 4).unwrap().unwrap(), [0; 4]);
        for n in 0..compressed.len() {
            assert!(
                inflate_complete(&compressed[..n], 4).unwrap().is_none(),
                "prefix {n}"
            );
        }
        let mut data = Vec::new();
        data.extend_from_slice(b"\x89PNG\r\n\x1a\n");
        chunk(&mut data, b"IHDR", &[0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0, 0]);
        let mut extra = compressed.to_vec();
        extra.extend_from_slice(&compressed[compressed.len() - 4..]);
        for invalid in [&compressed[..compressed.len() - 1], extra.as_slice()] {
            let mut malformed = data.clone();
            chunk(&mut malformed, b"IDAT", invalid);
            chunk(&mut malformed, b"IEND", &[]);
            assert!(validate(&malformed).is_err());
        }
        chunk(&mut data, b"IDAT", &compressed);
        chunk(&mut data, b"IEND", &[]);
        assert!(validate(&data).is_ok());
    }
}
