//! Linux attachment reader. One page per invocation. The parent enforces a
//! wall clock deadline and owns the process group. Only stdin contains the file.
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits};
use serde_json::json;
use std::{
    env,
    io::{self, Cursor, Read, Write},
    process::{Command, ExitCode, Stdio},
};

const BAD: u8 = 2;
const PDF_TOOLS: u8 = 3;
const TESSERACT: u8 = 4;
const PAGE: u8 = 5;
const LANG: u8 = 6;
const LIMIT: u8 = 7;
const INPUT: usize = 1_400_000;
const MAX_CHARS: usize = 10_000;
type ReadResult<T> = Result<T, u8>;

#[cfg(target_os = "linux")]
fn restrict() -> ReadResult<()> {
    use rustix::process::{Resource, Rlimit, getrlimit, setrlimit};
    for (resource, bound) in [
        (Resource::As, 640 * 1024 * 1024),
        (Resource::Core, 0),
        (Resource::Cpu, 16),
        (Resource::Fsize, 0),
        (Resource::Nofile, 128),
    ] {
        let cur = getrlimit(resource);
        let limit = Some(cur.current.unwrap_or(bound).min(bound));
        setrlimit(
            resource,
            Rlimit {
                current: limit,
                maximum: limit,
            },
        )
        .map_err(|_| LIMIT)?;
    }
    Ok(())
}

fn tool(program: &str, args: &[&str], data: &[u8], max: u64) -> ReadResult<Vec<u8>> {
    let ocr = program == "tesseract";
    let mut child = Command::new(program)
        .env_clear()
        .env("PATH", "/usr/local/bin:/usr/bin:/bin")
        .env("OMP_THREAD_LIMIT", "1")
        .env("LC_ALL", "C")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| if ocr { TESSERACT } else { PDF_TOOLS })?;
    let mut stdin = child.stdin.take().ok_or(BAD)?;
    let stdout = child.stdout.take().ok_or(BAD)?;
    let mut buffer = vec![];
    // Drain both pipes at the same time. A corrupt file may close stdin early.
    std::thread::scope(|s| {
        let writer = s.spawn(move || stdin.write_all(data));
        let res = stdout.take(max + 1).read_to_end(&mut buffer);
        let excessive = buffer.len() as u64 > max;
        if excessive || res.is_err() {
            let _ = child.kill();
        }
        let status = child.wait().map_err(|_| BAD)?;
        let written = writer.join().map_err(|_| BAD)?;
        if excessive {
            return Err(LIMIT);
        }
        if !status.success() {
            return Err(if ocr { TESSERACT } else { BAD });
        }
        written.map_err(|_| BAD)?;
        res.map_err(|_| BAD)?;
        Ok(buffer)
    })
}

fn language(value: &str) -> ReadResult<&str> {
    if value.is_empty()
        || value.len() > 48
        || value.split('+').any(|code| {
            code.is_empty() || !code.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
        })
    {
        return Err(LANG);
    }
    Ok(value)
}

fn scan(img: &[u8]) -> ReadResult<Vec<u8>> {
    let lang = env::var("FILA_OCR_LANG").unwrap_or_else(|_| "spa".into());
    tool(
        "tesseract",
        &["stdin", "stdout", "-l", language(&lang)?],
        img,
        512_000,
    )
}

// Decode the actual photo before passing a bitmap to the OCR engine. Limit
// decompressed dimensions, rotate phone pictures and composite alpha on white.
fn photo(input: &[u8]) -> ReadResult<Vec<u8>> {
    let format = image::guess_format(input).map_err(|_| BAD)?;
    if !matches!(format, ImageFormat::Jpeg | ImageFormat::Png) {
        return Err(BAD);
    }
    let mut limits = Limits::default();
    limits.max_image_width = Some(10_000);
    limits.max_image_height = Some(10_000);
    limits.max_alloc = Some(128 * 1024 * 1024);
    let mut reader = ImageReader::with_format(Cursor::new(input), format);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(|_| BAD)?;
    let (w, h) = decoder.dimensions();
    if w == 0
        || h == 0
        || w as u64 * h as u64 > 25_000_000
        || decoder.total_bytes() > 128 * 1024 * 1024
    {
        return Err(LIMIT);
    }
    let orientation = decoder.orientation().ok();
    let mut image = DynamicImage::from_decoder(decoder).map_err(|_| BAD)?;
    if w.max(h) > 2500 {
        image = image.thumbnail(2500, 2500);
    }
    if let Some(o) = orientation {
        image.apply_orientation(o);
    }
    let mut pixels = image.into_luma_alpha8();
    for px in pixels.pixels_mut() {
        let [v, a] = px.0;
        px.0 = [(255 - (255 - v as u16) * a as u16 / 255) as u8, 255];
    }
    let mut png = Cursor::new(vec![]);
    DynamicImage::ImageLumaA8(pixels)
        .grayscale()
        .write_to(&mut png, ImageFormat::Png)
        .map_err(|_| BAD)?;
    Ok(png.into_inner())
}

fn count(info: &[u8]) -> ReadResult<u32> {
    // Look for the poppler field from the end, after any metadata.
    String::from_utf8_lossy(info)
        .lines()
        .rev()
        .find_map(|line| line.strip_prefix("Pages:"))
        .and_then(|v| v.trim().parse::<u32>().ok())
        .filter(|&n| n > 0)
        .ok_or(BAD)
}

fn raster(input: &[u8], n: &str, preview: bool) -> ReadResult<Vec<u8>> {
    let png = tool(
        "pdftocairo",
        &[
            "-png",
            "-gray",
            "-singlefile",
            "-f",
            n,
            "-l",
            n,
            "-scale-to",
            if preview { "1536" } else { "2300" },
            "-",
            "-",
        ],
        input,
        8_000_000,
    )?;
    if !png.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err(BAD);
    }
    Ok(png)
}

fn report(raw: &[u8], method: &str, page: u32, pages: u32) -> serde_json::Value {
    let decoded = String::from_utf8_lossy(raw);
    let mut chars = decoded
        .trim()
        .chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'));
    let text: String = chars.by_ref().take(MAX_CHARS).collect();
    json!({"page":page,"pages":pages,"method":method,"text":text,"truncated":chars.next().is_some()})
}

fn extract(input: &[u8], page: u32, mode: &str) -> ReadResult<Vec<u8>> {
    if page == 0 || !matches!(mode, "auto" | "scan" | "preview") {
        return Err(PAGE);
    }
    let report = if input.starts_with(b"%PDF-") {
        let pages = count(&tool("pdfinfo", &["-"], input, 256_000)?)?;
        if page > pages {
            return Err(PAGE);
        }
        let n = page.to_string();
        if mode == "preview" {
            return raster(input, &n, true);
        }
        let layer = if mode == "auto" {
            tool(
                "pdftotext",
                &[
                    "-f", &n, "-l", &n, "-layout", "-enc", "UTF-8", "-nopgbrk", "-", "-",
                ],
                input,
                512_000,
            )?
        } else {
            vec![]
        };
        if String::from_utf8_lossy(&layer)
            .chars()
            .any(|c| c.is_alphanumeric())
        {
            report(&layer, "pdf", page, pages)
        } else {
            report(&scan(&raster(input, &n, false)?)?, "scan", page, pages)
        }
    } else {
        if page != 1 || mode != "auto" {
            return Err(PAGE);
        }
        report(&scan(&photo(input)?)?, "image", 1, 1)
    };
    serde_json::to_vec(&report).map_err(|_| BAD)
}

fn read() -> ReadResult<()> {
    #[cfg(target_os = "linux")]
    restrict()?;
    let mut args = env::args().skip(1);
    let page = args.next().ok_or(PAGE)?.parse().map_err(|_| PAGE)?;
    let mode = args.next().ok_or(PAGE)?;
    let mut input = vec![];
    io::stdin()
        .take(INPUT as u64 + 1)
        .read_to_end(&mut input)
        .map_err(|_| BAD)?;
    if input.is_empty() || input.len() > INPUT {
        return Err(BAD);
    }
    io::stdout()
        .write_all(&extract(&input, page, &mode)?)
        .map_err(|_| BAD)
}

fn main() -> ExitCode {
    read()
        .err()
        .map(ExitCode::from)
        .unwrap_or(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accept_installed_language_names_only() {
        for v in ["eng", "spa+cat", "spa+cat+eng", "chi_sim"] {
            assert_eq!(language(v), Ok(v));
        }
        for v in ["", "../spa", "eng++spa", "-l", "spa cat", "eng+", "spa/eng"] {
            assert_eq!(language(v), Err(LANG));
        }
    }
    #[test]
    fn report_counts_unicode_characters_and_removes_control_codes() {
        let v = report(b"\nA\tB\x00\x01\nC\r\n", "pdf", 3, 5);
        assert_eq!(
            v,
            json!({"method":"pdf","page":3,"pages":5,"text":"A\tB\nC","truncated":false})
        );
        let v = report("à".repeat(MAX_CHARS + 1).as_bytes(), "scan", 1, 1);
        assert_eq!(v["text"].as_str().unwrap().chars().count(), MAX_CHARS);
        assert_eq!(v["truncated"], true);
    }
    #[test]
    fn page_metadata_and_invalid_formats() {
        assert_eq!(
            count(b"Title: Pages: 8\nPages:            12\nPage size: A4"),
            Ok(12)
        );
        assert_eq!(count(b"Pages: 0\n"), Err(BAD));
        assert_eq!(count(b"Title: Pages: 1\n"), Err(BAD));
        assert_eq!(extract(b"not an image", 1, "auto"), Err(BAD));
        assert_eq!(extract(b"bad", 2, "scan"), Err(PAGE));
        assert_eq!(extract(b"%PDF-", 0, "auto"), Err(PAGE));
        assert_eq!(extract(b"%PDF-", 1, "invalid"), Err(PAGE));
    }
    #[test]
    fn transparent_pixels_become_white_on_a_receipt() {
        let mut file = Cursor::new(Vec::new());
        DynamicImage::new_rgba8(2, 2)
            .write_to(&mut file, ImageFormat::Png)
            .unwrap();
        let gray = photo(file.get_ref()).unwrap();
        assert_eq!(
            image::load_from_memory(&gray).unwrap().to_luma8().as_raw(),
            &[255, 255, 255, 255]
        );
    }
}
