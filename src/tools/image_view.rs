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
use image::{DynamicImage, ImageDecoder, ImageEncoder, ImageFormat, ImageReader, Limits};
use rustix::{
    fs,
    process::{Resource, Rlimit},
};
use serde_json::{Value, json};

use super::filesystem::{MutationRoot, same_snapshot};

const INPUT_LIMIT: usize = 4 * 1024 * 1024;
const OUTPUT_LIMIT: usize = 4 * 1024 * 1024;
const MAX_PIXELS: u64 = 4 * 1024 * 1024;
const MAX_DIMENSION: u32 = 4096;
const WORKER_MEMORY: u64 = 128 * 1024 * 1024;
const WALL_LIMIT: Duration = Duration::from_secs(4);
const INVALID: &str = "Invalid, unsupported or oversized image";
static DECODE: Mutex<()> = Mutex::new(());

pub(crate) fn view(root: &MutationRoot, path: &str) -> Result<Value, &'static str> {
    // No unbounded waiting queue, no idle worker. The guard also covers input
    // and response preparation; other gateway read tools remain independent.
    let _guard = DECODE.try_lock().map_err(|_| "Image decoder busy")?;
    let (file, before) = root.open_read_regular(path)?;
    let size = usize::try_from(before.st_size).map_err(|_| INVALID)?;
    if size == 0 || size > INPUT_LIMIT {
        return Err(INVALID);
    }
    // Stream directly into the anonymous input descriptor. The gateway
    // never retains a separate heap copy of the compressed file.
    let mut input =
        File::from(fs::memfd_create("veyl-image", fs::MemfdFlags::CLOEXEC).map_err(|_| INVALID)?);
    let copied =
        io::copy(&mut (&file).take(INPUT_LIMIT as u64 + 1), &mut input).map_err(|_| INVALID)?;
    let after = fs::fstat(&file).map_err(|_| INVALID)?;
    if copied != size as u64 || !same_snapshot(&before, &after) || after.st_nlink != 1 {
        return Err("Image changed during read");
    }
    input.rewind().map_err(|_| INVALID)?;
    let png = run_decoder(input).map_err(|_| INVALID)?;
    let encoded = STANDARD.encode(png);
    Ok(json!({"isError":false,"content":[{"type":"image","mimeType":"image/png","data":encoded}]}))
}

fn run_decoder(input: File) -> io::Result<Vec<u8>> {
    let mut child = Command::new("/proc/self/exe")
        .arg("--image-view-worker")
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
    thread::scope(|scope| {
        let reader = match thread::Builder::new().spawn_scoped(scope, move || {
            let mut output = Vec::new();
            stdout
                .take(OUTPUT_LIMIT as u64 + 1)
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
            || output.len() > OUTPUT_LIMIT
            || !output.starts_with(b"\x89PNG\r\n\x1a\n")
        {
            return Err(io::Error::other(INVALID));
        }
        Ok(output)
    })
}

fn limit(resource: Resource, ceiling: u64) -> Result<(), &'static str> {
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

pub(crate) fn worker() -> Result<(), &'static str> {
    limit(Resource::As, WORKER_MEMORY)?;
    limit(Resource::Cpu, 2)?;
    limit(Resource::Core, 0)?;
    let mut data = Vec::new();
    io::stdin()
        .lock()
        .take(INPUT_LIMIT as u64 + 1)
        .read_to_end(&mut data)
        .map_err(|_| INVALID)?;
    let mut out = BoundedWriter {
        inner: io::stdout().lock(),
        remaining: OUTPUT_LIMIT,
    };
    normalize(&data, &mut out)?;
    out.flush().map_err(|_| INVALID)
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
