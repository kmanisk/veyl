//! Scoped, one-shot image normalization. Untrusted compressed data is decoded
//! outside the gateway with bounded CPU, address space and output.
use std::{
    fs::File,
    io::{self, Cursor, Read, Seek, Write},
    process::{Command, Stdio},
    sync::Mutex,
    thread,
    time::{Duration, Instant},
};

use base64::{Engine, engine::general_purpose::STANDARD};
use image::{AnimationDecoder, DynamicImage, ImageDecoder, ImageEncoder, ImageFormat, ImageReader, Limits};
use rustix::{
    fs,
    process::{Resource, Rlimit},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::filesystem::{MutationRoot, same_snapshot};

const INPUT_LIMIT: usize = 4 * 1024 * 1024;
const OUTPUT_LIMIT: usize = 4 * 1024 * 1024;
const MAX_PIXELS: u64 = 4 * 1024 * 1024;
const MAX_DIMENSION: u32 = 4096;
const WORKER_MEMORY: u64 = 128 * 1024 * 1024;
const WALL_LIMIT: Duration = Duration::from_secs(4);
const INVALID: &str = "Invalid, unsupported or oversized image";
pub(super) const ORIGINAL_INPUT_LIMIT: usize = (8*1024*1024-64*1024)*3/4;
const ORIGINAL_PIXELS:u64=16*1024*1024;
static DECODE: Mutex<()> = Mutex::new(());

pub(crate) fn view(root: &MutationRoot, path: &str) -> Result<Value, &'static str> {
    let (file,before)=root.open_read_regular(path)?;
    view_file(&file,&before,false,None)
}

pub(super) fn original(file:&File,before:&fs::Stat)->Result<Value,&'static str> {
    view_file(file,before,true,None)
}

/// Retrieve bytes bound by an authenticated provider request.
pub(crate) fn provider_artifact(
    root: &MutationRoot,
    path: &str,
    digest: &str,
) -> Result<Value, &'static str> {
    let (file, stat) = root.open_read_regular(path)?;
    view_file(&file, &stat, true, Some(digest))
}

fn view_file(file:&File,before:&fs::Stat,original:bool,expected:Option<&str>)->Result<Value,&'static str> {
    // No unbounded waiting queue, no idle worker. The guard also covers input
    // and response preparation; other gateway read tools remain independent.
    let _guard = DECODE.try_lock().map_err(|_| "Image decoder busy")?;
    let size = usize::try_from(before.st_size).map_err(|_| INVALID)?;
    let input_limit = match (original, expected) {
        (_, Some(_)) => 512 * 1024,
        (true, None) => ORIGINAL_INPUT_LIMIT,
        (false, None) => INPUT_LIMIT,
    };
    if size == 0 || size > input_limit {
        return Err(INVALID);
    }
    // Stream directly into the anonymous input descriptor. The gateway
    // never retains a separate heap copy of the compressed file.
    let mut input =
        File::from(fs::memfd_create("veyl-image", fs::MemfdFlags::CLOEXEC|fs::MemfdFlags::ALLOW_SEALING).map_err(|_| INVALID)?);
    let copied =
        io::copy(&mut file.take(input_limit as u64 + 1), &mut input).map_err(|_| INVALID)?;
    let after = fs::fstat(file).map_err(|_| INVALID)?;
    if copied != size as u64 || !same_snapshot(before, &after) || after.st_nlink != 1 {
        return Err("Image changed during read");
    }
    fs::fcntl_add_seals(&input,fs::SealFlags::WRITE|fs::SealFlags::SHRINK|fs::SealFlags::GROW|fs::SealFlags::SEAL).map_err(|_| INVALID)?;
    input.rewind().map_err(|_| INVALID)?;
    if let Some(expected) = expected {
        let mut hash = Sha256::new();
        io::copy(&mut input, &mut hash).map_err(|_| INVALID)?;
        if format!("{:x}", hash.finalize()) != expected {
            return Err("Provider artifact SHA-256 mismatch");
        }
        input.rewind().map_err(|_| INVALID)?;
    }
    let output = run_decoder(input,original).map_err(|_| INVALID)?;
    if original && output.len()!=size {return Err(INVALID);}
    let mime=if original {mime_type(image::guess_format(&output).map_err(|_| INVALID)?)?}else{"image/png"};
    if expected.is_some()
        && (!matches!(mime, "image/png" | "image/jpeg" | "image/webp")
            || mime == "image/jpeg" && !output.ends_with(&[0xff, 0xd9]))
    {
        return Err(INVALID);
    }
    let encoded = STANDARD.encode(output);
    Ok(json!({"isError":false,"content":[{"type":"image","mimeType":mime,"data":encoded}]}))
}

fn mime_type(format:ImageFormat)->Result<&'static str,&'static str> {
    match format {
        ImageFormat::Png=>Ok("image/png"),
        ImageFormat::Jpeg=>Ok("image/jpeg"),
        ImageFormat::Gif=>Ok("image/gif"),
        ImageFormat::WebP=>Ok("image/webp"),
        _=>Err(INVALID),
    }
}

fn run_decoder(input: File,original:bool) -> io::Result<Vec<u8>> {
    let mut child = Command::new("/proc/self/exe")
        .arg(if original {"--image-view-original-worker"}else{"--image-view-worker"})
        .env_clear()
        .current_dir("/")
        .stdin(Stdio::from(input))
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let Some(stdout) = child.stdout.take() else {
        let _ = child.kill();
        let _ = child.wait();
        return Err(io::Error::other(INVALID));
    };
    let deadline = Instant::now() + WALL_LIMIT;
    let output_limit=if original {ORIGINAL_INPUT_LIMIT}else{OUTPUT_LIMIT};
    thread::scope(|scope| {
        let reader = match thread::Builder::new().spawn_scoped(scope, move || {
            let mut output = Vec::new();
            stdout
                .take(output_limit as u64 + 1)
                .read_to_end(&mut output)?;
            Ok::<_, io::Error>(output)
        }) {
            Ok(reader) => reader,
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(error);
            }
        };
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break Ok(status),
                Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(4)),
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    break Err(io::Error::other(INVALID));
                }
            }
        };
        let output = reader.join().map_err(|_| io::Error::other(INVALID))??;
        if !status?.success()
            || output.len() > output_limit
            || (!original && !output.starts_with(b"\x89PNG\r\n\x1a\n"))
        {
            return Err(io::Error::other(INVALID));
        }
        Ok(output)
    })
}

pub(super) fn limit(resource: Resource, ceiling: u64) -> Result<(), &'static str> {
    // Respect stricter inherited service limits; never attempt to raise them.
    let prior = rustix::process::getrlimit(resource);
    let hard = prior.maximum.map_or(ceiling, |value| value.min(ceiling));
    let soft = prior.current.map_or(hard, |value| value.min(hard));
    rustix::process::setrlimit(
        resource,
        Rlimit {
            current: Some(soft),
            maximum: Some(hard),
        },
    )
    .map_err(|_| "Cannot establish image resource limits")
}

pub(crate) fn worker(original:bool) -> Result<(), &'static str> {
    limit(Resource::As, if original {192*1024*1024}else{WORKER_MEMORY})?;
    limit(Resource::Cpu, 2)?;
    limit(Resource::Core, 0)?;
    let mut data = Vec::new();
    io::stdin()
        .lock()
        .take((if original {ORIGINAL_INPUT_LIMIT}else{INPUT_LIMIT}) as u64 + 1)
        .read_to_end(&mut data)
        .map_err(|_| INVALID)?;
    let mut out = BoundedWriter {
        inner: io::stdout().lock(),
        remaining: if original {ORIGINAL_INPUT_LIMIT}else{OUTPUT_LIMIT},
    };
    if original {
        validate_original(&data)?;
        out.write_all(&data).map_err(|_|INVALID)?;
    } else {
        normalize(&data, &mut out)?;
    }
    out.flush().map_err(|_| INVALID)
}

fn original_limits()->Limits {
    let mut limits=Limits::default();
    limits.max_image_width=Some(16384);
    limits.max_image_height=Some(16384);
    limits.max_alloc=Some(96*1024*1024);
    limits
}

fn original_decoder(decoder:&mut impl ImageDecoder)->Result<(),&'static str>{
    let (w,h)=decoder.dimensions();
    if w==0||h==0||u64::from(w)*u64::from(h)>ORIGINAL_PIXELS||decoder.total_bytes()>64*1024*1024 {return Err(INVALID);}
    decoder.set_limits(original_limits()).map_err(|_|INVALID)
}

fn original_frames(frames:image::Frames<'_>)->Result<(),&'static str>{
    let mut total=0u64;
    let mut count=0usize;
    for frame in frames {
        let frame=frame.map_err(|_|INVALID)?;
        let (w,h)=frame.buffer().dimensions();
        total=total.checked_add(u64::from(w)*u64::from(h)).ok_or(INVALID)?;
        count+=1;
        if w==0||h==0||count>256||total>ORIGINAL_PIXELS {return Err(INVALID);}
    }
    if count==0 {Err(INVALID)}else{Ok(())}
}

// Validate the encoded container as well as decoding pixels. Unlike the
// normalized interface, original bytes may contain later animation frames.
// Refuse malformed containers and cap the total decoded animation pixels.
fn validate_original(data:&[u8])->Result<(),&'static str>{
    if data.is_empty()||data.len()>ORIGINAL_INPUT_LIMIT {return Err(INVALID);}
    let format=image::guess_format(data).map_err(|_|INVALID)?;
    mime_type(format)?;
    match format {
        ImageFormat::Png=>{
            validate_png_structure(data)?;
            let mut decoder=image::codecs::png::PngDecoder::new(Cursor::new(data)).map_err(|_|INVALID)?;
            original_decoder(&mut decoder)?;
            if decoder.is_apng().map_err(|_|INVALID)? {
                original_frames(decoder.apng().map_err(|_|INVALID)?.into_frames())
            } else {
                DynamicImage::from_decoder(decoder).map_err(|_|INVALID)?;
                Ok(())
            }
        }
        ImageFormat::Gif=>{
            if data.len()<14||data.last()!=Some(&0x3b) {return Err(INVALID);}
            let mut decoder=image::codecs::gif::GifDecoder::new(Cursor::new(data)).map_err(|_|INVALID)?;
            original_decoder(&mut decoder)?;
            original_frames(decoder.into_frames())
        }
        ImageFormat::WebP=>{
            validate_webp_structure(data)?;
            let mut decoder=image::codecs::webp::WebPDecoder::new(Cursor::new(data)).map_err(|_|INVALID)?;
            original_decoder(&mut decoder)?;
            if decoder.has_animation(){original_frames(decoder.into_frames())}
            else {DynamicImage::from_decoder(decoder).map_err(|_|INVALID)?;Ok(())}
        }
        ImageFormat::Jpeg=>{
            if data.len()<8||!data.windows(2).any(|b|b==[0xff,0xd9]) {return Err(INVALID);}
            let mut reader=ImageReader::with_format(Cursor::new(data),format);
            reader.limits(original_limits());
            let mut decoder=reader.into_decoder().map_err(|_|INVALID)?;
            original_decoder(&mut decoder)?;
            DynamicImage::from_decoder(decoder).map_err(|_|INVALID)?;
            Ok(())
        }
        _=>Err(INVALID),
    }
}

pub(crate) fn validate_png_structure(data:&[u8])->Result<(),&'static str>{
    let mut table=[0u32;256];
    for (i,cell) in table.iter_mut().enumerate() {
        let mut c=i as u32;
        for _ in 0..8 {c=if c&1!=0 {(c>>1)^0xedb88320}else{c>>1};}
        *cell=c;
    }
    let mut offset=8usize;
    let mut first=true;
    while let Some(header)=data.get(offset..offset+8) {
        let length=u32::from_be_bytes(header[..4].try_into().map_err(|_|INVALID)?) as usize;
        let kind=&header[4..];
        let end=offset.checked_add(8).and_then(|n|n.checked_add(length)).ok_or(INVALID)?;
        let expected=u32::from_be_bytes(data.get(end..end+4).ok_or(INVALID)?.try_into().map_err(|_|INVALID)?);
        let actual=data.get(offset+4..end).ok_or(INVALID)?.iter().fold(!0u32,|crc,&b|table[((crc^u32::from(b))&255)as usize]^(crc>>8))^!0u32;
        if expected!=actual||first&&(kind!=b"IHDR"||length!=13) {return Err(INVALID);}
        first=false;
        offset=end+4;
        if kind==b"IEND" {return if length==0&&offset==data.len(){Ok(())}else{Err(INVALID)};}
    }
    Err(INVALID)
}

fn validate_webp_structure(data:&[u8])->Result<(),&'static str>{
    if data.len()<20 {return Err(INVALID);}
    let size=u32::from_le_bytes(data[4..8].try_into().map_err(|_|INVALID)?) as usize;
    if size.checked_add(8)!=Some(data.len()) {return Err(INVALID);}
    let mut offset=12usize;
    let mut image=false;
    while let Some(header)=data.get(offset..offset+8) {
        let length=u32::from_le_bytes(header[4..8].try_into().map_err(|_|INVALID)?) as usize;
        image|=matches!(&header[..4],b"VP8 "|b"VP8L"|b"VP8X");
        offset=offset.checked_add(8).and_then(|n|n.checked_add(length)).and_then(|n|n.checked_add(length&1)).ok_or(INVALID)?;
        if offset>data.len(){return Err(INVALID);}
    }
    if image&&offset==data.len(){Ok(())}else{Err(INVALID)}
}

struct BoundedWriter<W> {
    inner: W,
    remaining: usize,
}

impl<W: Write> Write for BoundedWriter<W> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        if data.len() > self.remaining {
            return Err(io::Error::other(INVALID));
        }
        let n = self.inner.write(data)?;
        self.remaining -= n;
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

fn normalize(data: &[u8], output: impl Write) -> Result<(), &'static str> {
    if data.is_empty() || data.len() > INPUT_LIMIT {
        return Err(INVALID);
    }
    let format = image::guess_format(data).map_err(|_| INVALID)?;
    if !matches!(
        format,
        ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::Gif | ImageFormat::WebP
    ) {
        return Err(INVALID);
    }
    let mut reader = ImageReader::with_format(Cursor::new(data), format);
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_DIMENSION);
    limits.max_image_height = Some(MAX_DIMENSION);
    limits.max_alloc = Some(48 * 1024 * 1024);
    reader.limits(limits);
    let decoder = reader.into_decoder().map_err(|_| INVALID)?;
    let (width, height) = decoder.dimensions();
    if width == 0
        || height == 0
        || width > MAX_DIMENSION
        || height > MAX_DIMENSION
        || u64::from(width) * u64::from(height) > MAX_PIXELS
        || decoder.total_bytes() > 32 * 1024 * 1024
    {
        return Err(INVALID);
    }
    // Return decoded pixels, not original container metadata, trailing bytes,
    // or unchecked later animation frames. Normalization is intentionally lossy
    // for high-bit-depth images and animation, not an original-file exporter.
    let pixels = DynamicImage::from_decoder(decoder)
        .map_err(|_| INVALID)?
        .into_rgba8();
    image::codecs::png::PngEncoder::new(output)
        .write_image(
            pixels.as_raw(),
            width,
            height,
            image::ExtendedColorType::Rgba8,
        )
        .map_err(|_| INVALID)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::GenericImageView;
    #[test]
    fn normalize_supported_formats_and_reject_invalid() {
        for format in [
            ImageFormat::Png,
            ImageFormat::Jpeg,
            ImageFormat::Gif,
            ImageFormat::WebP,
        ] {
            let mut encoded = Cursor::new(Vec::new());
            DynamicImage::new_rgb8(4, 3)
                .write_to(&mut encoded, format)
                .unwrap();
            let mut result = Vec::new();
            normalize(encoded.get_ref(), &mut result).unwrap();
            assert_eq!(
                image::load_from_memory(&result).unwrap().dimensions(),
                (4, 3)
            );
        }
        for bad in [b"not an image".as_slice(), b"\x89PNG\r\n\x1a\n".as_slice()] {
            assert!(normalize(bad, Vec::new()).is_err());
        }
    }

    #[test]
    fn reject_pixel_and_output_limits() {
        let mut encoded = Cursor::new(Vec::new());
        DynamicImage::new_rgb8(2049, 2048)
            .write_to(&mut encoded, ImageFormat::Png)
            .unwrap();
        assert!(normalize(encoded.get_ref(), Vec::new()).is_err());
        let mut small = Cursor::new(Vec::new());
        DynamicImage::new_rgb8(2, 2)
            .write_to(&mut small, ImageFormat::Png)
            .unwrap();
        let mut out = BoundedWriter {
            inner: Vec::new(),
            remaining: 12,
        };
        assert!(normalize(small.get_ref(), &mut out).is_err());
        assert!(out.inner.len() <= 12);
    }
}
