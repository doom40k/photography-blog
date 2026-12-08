use crate::config::{
    ImageOutputFormat, CACHE_DIR_PATH, CACHE_IMAGES_PATH, IMAGE_PATH, THUMBS_PATH,
};
use exif::{self, Exif, In, Rational, Tag, Value};
use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::{CompressionType, FilterType as PngFilterType, PngEncoder};
use image::imageops::FilterType;
use image::{DynamicImage, ImageEncoder, ImageFormat};
use ravif::{AlphaColorMode, Encoder as AvifEncoder, Img};
use rgb::FromSlice;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::BufReader;
use std::path::{Component, Path, PathBuf};
use urlencoding::encode;

#[derive(Debug, Deserialize, Serialize, Clone, PartialEq)]
pub struct Coord {
    pub lat: f64,
    pub lng: f64,
}

#[derive(Debug, Deserialize, Serialize, Clone, Default, PartialEq)]
pub struct ExifInfo {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shutter: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aperture: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub focal: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub iso: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub coord: Option<Coord>,
    #[serde(default)]
    pub parsed: bool,
    #[serde(skip)]
    pub orientation: u32,
}

#[derive(Debug, Clone, Copy)]
pub struct OptimizeOptions {
    pub compress_images: bool,
    pub generate_thumbs: bool,
    pub format: ImageOutputFormat,
    pub image_max_width: u32,
    pub image_quality: u8,
    pub thumb_width: u32,
    pub thumb_quality: u8,
    pub orientation: u32,
}

#[derive(Debug, Clone)]
pub struct OptimizedImageResult {
    pub display_rel: String,
    pub thumb_rel: Option<String>,
    pub src_bytes: u64,
    pub display_bytes: u64,
    pub thumb_bytes: u64,
}

fn rational_to_f64(r: Rational) -> Option<f64> {
    if r.denom == 0 {
        None
    } else {
        Some(r.num as f64 / r.denom as f64)
    }
}

fn dms_to_decimal(dms: &[Rational]) -> Option<f64> {
    if dms.len() < 3 {
        return None;
    }
    let d = rational_to_f64(dms[0])?;
    let m = rational_to_f64(dms[1])?;
    let s = rational_to_f64(dms[2])?;
    Some(d + m / 60.0 + s / 3600.0)
}

fn get_gps_coord(ef: &Exif) -> Option<Coord> {
    let lat_field = ef.get_field(Tag::GPSLatitude, In::PRIMARY)?;
    let lng_field = ef.get_field(Tag::GPSLongitude, In::PRIMARY)?;

    let (lat_dms, lng_dms) = match (&lat_field.value, &lng_field.value) {
        (Value::Rational(lat), Value::Rational(lng)) => (lat, lng),
        _ => return None,
    };

    let mut latv = dms_to_decimal(lat_dms)?;
    let mut lngv = dms_to_decimal(lng_dms)?;

    if let Some(lat_ref) = get_exif_field(ef, Tag::GPSLatitudeRef, In::PRIMARY) {
        if lat_ref.trim().eq_ignore_ascii_case("S") {
            latv = -latv.abs();
        }
    }
    if let Some(lng_ref) = get_exif_field(ef, Tag::GPSLongitudeRef, In::PRIMARY) {
        if lng_ref.trim().eq_ignore_ascii_case("W") {
            lngv = -lngv.abs();
        }
    }

    Some(Coord {
        lat: latv,
        lng: lngv,
    })
}

pub fn get_exif_field(ex: &Exif, tag: Tag, ifd: In) -> Option<String> {
    ex.get_field(tag, ifd)
        .map(|f| f.display_value().to_string().trim().to_string())
        .filter(|s| !s.is_empty())
}

fn get_orientation(ex: &Exif) -> u32 {
    if let Some(field) = ex.get_field(Tag::Orientation, In::PRIMARY) {
        if let Some(v) = field.value.get_uint(0) {
            return v;
        }
    }
    1
}

fn format_focal(raw: Option<String>) -> Option<String> {
    raw.map(|s| {
        let trimmed = s.trim();
        let lower = trimmed.to_ascii_lowercase();
        if lower.ends_with("mm") {
            trimmed.replace(" mm", "mm")
        } else {
            format!("{}mm", trimmed)
        }
    })
}

fn format_aperture(raw: Option<String>) -> Option<String> {
    raw.map(|s| {
        let trimmed = s.trim();
        let lower = trimmed.to_ascii_lowercase();
        if lower.starts_with("f/") {
            trimmed.to_string()
        } else {
            format!("f/{}", trimmed)
        }
    })
}

fn format_shutter(raw: Option<String>) -> Option<String> {
    raw.map(|s| {
        let trimmed = s.trim();
        let lower = trimmed.to_ascii_lowercase();
        if lower.ends_with('s') || lower.ends_with("sec") || lower.ends_with("sec.") {
            trimmed.to_string()
        } else {
            format!("{}s", trimmed)
        }
    })
}

fn format_iso(raw: Option<String>) -> Option<String> {
    raw.map(|s| s.trim().to_string())
}

pub fn normalize_exif(mut info: ExifInfo) -> ExifInfo {
    info.focal = format_focal(info.focal);
    info.aperture = format_aperture(info.aperture);
    info.shutter = format_shutter(info.shutter);
    info.iso = format_iso(info.iso);
    info
}

pub fn merge_exif(auto: Option<ExifInfo>, manual: Option<ExifInfo>) -> Option<ExifInfo> {
    match (auto, manual) {
        (None, None) => None,
        (Some(a), None) => Some(normalize_exif(a)),
        (None, Some(mut m)) => {
            m.parsed = m.focal.is_some()
                || m.iso.is_some()
                || m.shutter.is_some()
                || m.aperture.is_some()
                || m.model.is_some()
                || m.date.is_some()
                || m.coord.is_some();
            Some(normalize_exif(m))
        }
        (Some(a), Some(m)) => {
            let merged = ExifInfo {
                shutter: m.shutter.or(a.shutter),
                model: m.model.or(a.model),
                aperture: m.aperture.or(a.aperture),
                focal: m.focal.or(a.focal),
                iso: m.iso.or(a.iso),
                date: m.date.or(a.date),
                coord: m.coord.or(a.coord),
                parsed: true,
                orientation: if a.orientation != 0 { a.orientation } else { 1 },
            };
            Some(normalize_exif(merged))
        }
    }
}

pub fn get_exif_from_image(image_path: &Path) -> ExifInfo {
    let mut ret = ExifInfo {
        orientation: 1,
        ..Default::default()
    };

    let Ok(file) = File::open(image_path) else {
        eprintln!("Could not open image file: {}", image_path.display());
        return ret;
    };

    let mut bufreader = BufReader::new(&file);
    let exifreader = exif::Reader::new();
    match exifreader.read_from_container(&mut bufreader) {
        Ok(ef) => {
            ret.shutter = get_exif_field(&ef, Tag::ExposureTime, In::PRIMARY);
            ret.model = get_exif_field(&ef, Tag::Model, In::PRIMARY);
            ret.aperture = get_exif_field(&ef, Tag::FNumber, In::PRIMARY);
            ret.iso = get_exif_field(&ef, Tag::PhotographicSensitivity, In::PRIMARY);
            ret.focal = get_exif_field(&ef, Tag::FocalLengthIn35mmFilm, In::PRIMARY)
                .or_else(|| get_exif_field(&ef, Tag::FocalLength, In::PRIMARY));
            ret.date = get_exif_field(&ef, Tag::DateTimeOriginal, In::PRIMARY)
                .or_else(|| get_exif_field(&ef, Tag::DateTimeDigitized, In::PRIMARY))
                .or_else(|| get_exif_field(&ef, Tag::DateTime, In::PRIMARY));
            ret.coord = get_gps_coord(&ef);
            ret.orientation = get_orientation(&ef);
            ret.parsed = ret.shutter.is_some()
                || ret.model.is_some()
                || ret.aperture.is_some()
                || ret.iso.is_some()
                || ret.focal.is_some()
                || ret.date.is_some()
                || ret.coord.is_some();
            ret
        }
        Err(_) => ret,
    }
}

pub fn is_remote_url(raw: &str) -> bool {
    let trimmed = raw.trim();
    trimmed.starts_with("http://")
        || trimmed.starts_with("https://")
        || trimmed.starts_with("//")
        || trimmed.starts_with("data:")
}

/// Normalize a local image reference (e.g. "a1.jpg", "/image/a1.jpg", "./image/foo/c.jpg")
/// into a safe relative path inside `image_root` using forward slashes.
pub fn resolve_local_image_rel(raw: &str, image_root: &Path) -> Option<String> {
    if is_remote_url(raw) {
        return None;
    }

    let trimmed = raw.trim().replace('\\', "/");
    let mut normalized = trimmed.as_str();
    loop {
        if let Some(rest) = normalized.strip_prefix('/') {
            normalized = rest;
        } else if let Some(rest) = normalized.strip_prefix("./") {
            normalized = rest;
        } else {
            break;
        }
    }
    let rel = normalized
        .strip_prefix(&format!("{}/", IMAGE_PATH))
        .unwrap_or(normalized);

    if rel.is_empty() {
        return None;
    }

    let rel_path = Path::new(rel);
    for comp in rel_path.components() {
        match comp {
            Component::Normal(_) => {}
            _ => return None,
        }
    }

    let disk_path = image_root.join(rel_path);
    if disk_path.is_file() {
        Some(rel.to_string())
    } else {
        None
    }
}

pub fn encode_url_segments(base_url: &str, prefix: &str, rel_path: &str) -> String {
    let mut parts: Vec<String> = Vec::new();
    let base_trimmed = base_url.trim_matches('/');
    if !base_trimmed.is_empty() {
        for seg in base_trimmed.split('/').filter(|s| !s.is_empty()) {
            parts.push(encode(seg).into_owned());
        }
    }
    for seg in prefix.split('/').filter(|s| !s.is_empty()) {
        parts.push(encode(seg).into_owned());
    }
    for seg in rel_path.split('/').filter(|s| !s.is_empty()) {
        parts.push(encode(seg).into_owned());
    }
    format!("/{}", parts.join("/"))
}

pub fn extract_file_name(pic_url: &str) -> String {
    let no_query = pic_url.split(['?', '#']).next().unwrap_or(pic_url);
    Path::new(no_query)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(no_query)
        .to_string()
}

pub fn supports_static_reencode(rel_path: &str) -> bool {
    matches!(
        Path::new(rel_path)
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .as_deref(),
        Some("jpg") | Some("jpeg") | Some("png") | Some("webp")
    )
}

pub fn thumb_public_url(base_url: &str, rel_path: &str) -> String {
    encode_url_segments(base_url, THUMBS_PATH, rel_path)
}

fn replace_ext_avif(rel_path: &str) -> String {
    let p = Path::new(rel_path);
    let mut out = p.with_extension("avif");
    if out == p {
        out = PathBuf::from(format!("{}.avif", rel_path));
    }
    out.to_string_lossy().replace('\\', "/")
}

fn apply_orientation(img: DynamicImage, orientation: u32) -> DynamicImage {
    match orientation {
        2 => img.fliph(),
        3 => img.rotate180(),
        4 => img.flipv(),
        5 => img.rotate90().fliph(),
        6 => img.rotate90(),
        7 => img.rotate270().fliph(),
        8 => img.rotate270(),
        _ => img,
    }
}

fn cache_fingerprint(src: &Path) -> Option<String> {
    let meta = fs::metadata(src).ok()?;
    let modified = meta
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_nanos();
    Some(format!("{}:{}", meta.len(), modified))
}

fn cache_meta_path(cache: &Path) -> PathBuf {
    let mut os = cache.as_os_str().to_os_string();
    os.push(".meta");
    PathBuf::from(os)
}

fn is_cache_fresh(src: &Path, cache: &Path) -> bool {
    let Ok(cache_meta) = fs::metadata(cache) else {
        return false;
    };
    if cache_meta.len() == 0 {
        return false;
    }
    let Some(expected) = cache_fingerprint(src) else {
        return false;
    };
    fs::read_to_string(cache_meta_path(cache))
        .map(|actual| actual.trim() == expected)
        .unwrap_or(false)
}

fn copy_cached_to_dest(src: &Path, cache: &Path, dest: &Path) -> Option<u64> {
    if !is_cache_fresh(src, cache) {
        return None;
    }
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).ok()?;
    }
    fs::copy(cache, dest).ok()
}

fn write_with_cache(src: &Path, cache: &Path, dest: &Path, bytes: &[u8]) -> Result<u64, String> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("创建目录 {} 失败: {}", parent.display(), e))?;
    }
    fs::write(dest, bytes).map_err(|e| format!("写入图片 {} 失败: {}", dest.display(), e))?;

    if let Some(parent) = cache.parent() {
        if fs::create_dir_all(parent).is_ok() && fs::write(cache, bytes).is_ok() {
            if let Some(fp) = cache_fingerprint(src) {
                let _ = fs::write(cache_meta_path(cache), fp);
            }
        }
    }
    Ok(bytes.len() as u64)
}

fn encode_avif_bytes(img: &DynamicImage, quality: u8, speed: u8) -> Result<Vec<u8>, String> {
    let q = quality.clamp(1, 100) as f32;
    let enc = AvifEncoder::new()
        .with_quality(q)
        .with_alpha_quality(q)
        .with_speed(speed.clamp(1, 10))
        .with_num_threads(Some(2))
        .with_alpha_color_mode(AlphaColorMode::UnassociatedClean);

    let (w, h) = (img.width() as usize, img.height() as usize);
    let encoded = if img.color().has_alpha() {
        let rgba = img.to_rgba8();
        enc.encode_rgba(Img::new(rgba.as_raw().as_rgba(), w, h))
            .map_err(|e| format!("AVIF 编码失败: {}", e))?
    } else {
        let rgb = img.to_rgb8();
        enc.encode_rgb(Img::new(rgb.as_raw().as_rgb(), w, h))
            .map_err(|e| format!("AVIF 编码失败: {}", e))?
    };

    Ok(encoded.avif_file)
}

fn encode_original_bytes(img: &DynamicImage, ext: &str, quality: u8) -> Result<Vec<u8>, String> {
    let mut buf = Vec::new();
    match ext {
        "jpg" | "jpeg" => {
            let rgb = img.to_rgb8();
            let mut enc = JpegEncoder::new_with_quality(&mut buf, quality.clamp(1, 100));
            enc.encode(
                rgb.as_raw(),
                rgb.width(),
                rgb.height(),
                image::ColorType::Rgb8,
            )
            .map_err(|e| format!("JPEG 编码失败: {}", e))?;
        }
        "png" => {
            let enc = PngEncoder::new_with_quality(
                &mut buf,
                CompressionType::Best,
                PngFilterType::Adaptive,
            );
            if img.color().has_alpha() {
                let rgba = img.to_rgba8();
                enc.write_image(
                    rgba.as_raw(),
                    rgba.width(),
                    rgba.height(),
                    image::ColorType::Rgba8,
                )
                .map_err(|e| format!("PNG 编码失败: {}", e))?;
            } else {
                let rgb = img.to_rgb8();
                enc.write_image(
                    rgb.as_raw(),
                    rgb.width(),
                    rgb.height(),
                    image::ColorType::Rgb8,
                )
                .map_err(|e| format!("PNG 编码失败: {}", e))?;
            }
        }
        "webp" => {
            let mut cursor = std::io::Cursor::new(&mut buf);
            if img.color().has_alpha() {
                img.to_rgba8()
                    .write_to(&mut cursor, ImageFormat::WebP)
                    .map_err(|e| format!("WebP 编码失败: {}", e))?;
            } else {
                img.to_rgb8()
                    .write_to(&mut cursor, ImageFormat::WebP)
                    .map_err(|e| format!("WebP 编码失败: {}", e))?;
            }
        }
        _ => {
            let mut cursor = std::io::Cursor::new(&mut buf);
            img.write_to(&mut cursor, ImageFormat::Jpeg)
                .map_err(|e| format!("图片编码失败: {}", e))?;
        }
    }
    Ok(buf)
}

fn encode_for_target(
    img: &DynamicImage,
    format: ImageOutputFormat,
    orig_ext: &str,
    quality: u8,
    avif_speed: u8,
) -> Result<Vec<u8>, String> {
    match format {
        ImageOutputFormat::Avif => encode_avif_bytes(img, quality, avif_speed),
        ImageOutputFormat::Original => encode_original_bytes(img, orig_ext, quality),
    }
}

/// Optimize a local image: generate compressed display image in `public/image/` (if enabled)
/// and grid thumbnail in `public/thumbs/` (if enabled), using `.blog-cache/` for incremental builds.
pub fn optimize_local_image(
    image_root: &Path,
    public_root: &Path,
    rel_path: &str,
    opts: &OptimizeOptions,
) -> Result<OptimizedImageResult, String> {
    let src_path = image_root.join(rel_path);
    let src_bytes = fs::metadata(&src_path).map(|m| m.len()).unwrap_or(0);

    // Animated GIFs or unsupported formats are copied directly without re-encoding.
    if !supports_static_reencode(rel_path) {
        if opts.compress_images {
            let dest = public_root.join(IMAGE_PATH).join(rel_path);
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("创建目录 {} 失败: {}", parent.display(), e))?;
            }
            fs::copy(&src_path, &dest)
                .map_err(|e| format!("复制图片 {} 失败: {}", dest.display(), e))?;
        }
        return Ok(OptimizedImageResult {
            display_rel: rel_path.to_string(),
            thumb_rel: None,
            src_bytes,
            display_bytes: src_bytes,
            thumb_bytes: 0,
        });
    }

    let orig_ext = Path::new(rel_path)
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    let out_rel = match opts.format {
        ImageOutputFormat::Avif => replace_ext_avif(rel_path),
        ImageOutputFormat::Original => rel_path.to_string(),
    };
    let fmt_tag = match opts.format {
        ImageOutputFormat::Avif => "avif",
        ImageOutputFormat::Original => "orig",
    };

    let display_rel = if opts.compress_images {
        out_rel.clone()
    } else {
        rel_path.to_string()
    };
    let display_dest = public_root.join(IMAGE_PATH).join(&display_rel);
    let display_cache = Path::new(CACHE_IMAGES_PATH)
        .join(format!(
            "{}_w{}_q{}_o{}",
            fmt_tag, opts.image_max_width, opts.image_quality, opts.orientation
        ))
        .join(&display_rel);

    let thumb_dest = public_root.join(THUMBS_PATH).join(&out_rel);
    let thumb_cache = Path::new(CACHE_DIR_PATH)
        .join(format!(
            "{}_w{}_q{}_o{}",
            fmt_tag, opts.thumb_width, opts.thumb_quality, opts.orientation
        ))
        .join(&out_rel);

    let cached_display = if opts.compress_images {
        copy_cached_to_dest(&src_path, &display_cache, &display_dest)
    } else {
        Some(src_bytes)
    };
    let cached_thumb = if opts.generate_thumbs {
        copy_cached_to_dest(&src_path, &thumb_cache, &thumb_dest)
    } else {
        Some(0)
    };

    if let (Some(d_bytes), Some(t_bytes)) = (cached_display, cached_thumb) {
        return Ok(OptimizedImageResult {
            display_rel,
            thumb_rel: if opts.generate_thumbs {
                Some(out_rel)
            } else {
                None
            },
            src_bytes,
            display_bytes: d_bytes,
            thumb_bytes: t_bytes,
        });
    }

    // Decode & orient source image once for both display and thumbnail outputs.
    let decoded = image::open(&src_path)
        .map_err(|e| format!("解码图片 {} 失败: {}", src_path.display(), e))?;
    let oriented = apply_orientation(decoded, opts.orientation);

    let mut display_bytes = src_bytes;
    let display_base: DynamicImage;

    if opts.compress_images {
        let (w, h) = (oriented.width(), oriented.height());
        let max_w = opts.image_max_width;
        let was_resized = max_w > 0 && (w > max_w || h > max_w);
        display_base = if was_resized {
            oriented.resize(max_w, max_w, FilterType::Lanczos3)
        } else {
            oriented
        };

        if cached_display.is_none() {
            let encoded = encode_for_target(
                &display_base,
                opts.format,
                &orig_ext,
                opts.image_quality,
                6,
            )?;
            // Size guard: when keeping original format/size/orientation, never bloat the file.
            if opts.format == ImageOutputFormat::Original
                && !was_resized
                && opts.orientation <= 1
                && encoded.len() as u64 >= src_bytes
            {
                let raw = fs::read(&src_path)
                    .map_err(|e| format!("读取原图 {} 失败: {}", src_path.display(), e))?;
                display_bytes = write_with_cache(&src_path, &display_cache, &display_dest, &raw)?;
            } else {
                display_bytes =
                    write_with_cache(&src_path, &display_cache, &display_dest, &encoded)?;
            }
        } else if let Some(b) = cached_display {
            display_bytes = b;
        }
    } else {
        display_base = oriented;
    }

    let mut thumb_bytes = 0u64;
    if opts.generate_thumbs {
        if let Some(b) = cached_thumb {
            thumb_bytes = b;
        } else {
            let (dw, dh) = (display_base.width(), display_base.height());
            let thumb_img = if dw > opts.thumb_width || dh > opts.thumb_width {
                display_base.resize(opts.thumb_width, opts.thumb_width, FilterType::Lanczos3)
            } else {
                display_base
            };
            let encoded_thumb = encode_for_target(
                &thumb_img,
                opts.format,
                &orig_ext,
                opts.thumb_quality,
                7,
            )?;
            thumb_bytes =
                write_with_cache(&src_path, &thumb_cache, &thumb_dest, &encoded_thumb)?;
        }
    }

    Ok(OptimizedImageResult {
        display_rel,
        thumb_rel: if opts.generate_thumbs {
            Some(out_rel)
        } else {
            None
        },
        src_bytes,
        display_bytes,
        thumb_bytes,
    })
}

pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= MB {
        format!("{:.2} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{} B", bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn test_dms_to_decimal_and_zero_denom_guard() {
        let valid = [
            Rational { num: 30, denom: 1 },
            Rational { num: 15, denom: 1 },
            Rational {
                num: 3600,
                denom: 100,
            },
        ];
        let val = dms_to_decimal(&valid).unwrap();
        assert!((val - 30.26).abs() < 1e-6);

        let zero_denom = [
            Rational { num: 30, denom: 0 },
            Rational { num: 15, denom: 1 },
            Rational { num: 0, denom: 1 },
        ];
        assert!(dms_to_decimal(&zero_denom).is_none());
        assert!(dms_to_decimal(&valid[..2]).is_none());
    }

    #[test]
    fn test_resolve_local_image_rel() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let base = std::env::temp_dir().join(format!("blog_cli_rel_test_{}", nonce));
        let root = base.join("image");
        fs::create_dir_all(root.join("sub")).unwrap();
        fs::write(root.join("sample.jpg"), b"img").unwrap();
        fs::write(root.join("sub/c.jpg"), b"img").unwrap();

        assert_eq!(
            resolve_local_image_rel("sample.jpg", &root).as_deref(),
            Some("sample.jpg")
        );
        assert_eq!(
            resolve_local_image_rel("/image/sample.jpg", &root).as_deref(),
            Some("sample.jpg")
        );
        assert_eq!(
            resolve_local_image_rel("./sample.jpg", &root).as_deref(),
            Some("sample.jpg")
        );
        assert_eq!(
            resolve_local_image_rel("./image/sub/c.jpg", &root).as_deref(),
            Some("sub/c.jpg")
        );
        assert_eq!(resolve_local_image_rel("../Cargo.toml", &root), None);
        assert_eq!(
            resolve_local_image_rel("https://example.com/a.jpg", &root),
            None
        );

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn test_format_exif_fields() {
        let ex = normalize_exif(ExifInfo {
            focal: Some("26".to_string()),
            aperture: Some("1.6".to_string()),
            shutter: Some("1/1339".to_string()),
            iso: Some("50".to_string()),
            parsed: true,
            ..Default::default()
        });
        assert_eq!(ex.focal.as_deref(), Some("26mm"));
        assert_eq!(ex.aperture.as_deref(), Some("f/1.6"));
        assert_eq!(ex.shutter.as_deref(), Some("1/1339s"));
        assert_eq!(ex.iso.as_deref(), Some("50"));
    }

    #[test]
    fn test_optimize_local_image_avif_and_original_modes() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let base = std::env::temp_dir().join(format!("blog_cli_opt_test_{}", nonce));
        let img_root = base.join("image");
        let pub_root = base.join("public");
        fs::create_dir_all(&img_root).unwrap();

        // Create a deterministic 64x64 test PNG image
        let mut img = image::RgbImage::new(64, 64);
        for (x, y, px) in img.enumerate_pixels_mut() {
            *px = image::Rgb([(x * 4) as u8, (y * 4) as u8, ((x + y) * 2) as u8]);
        }
        let src_file = img_root.join("sample.png");
        img.save(&src_file).unwrap();

        let avif_opts = OptimizeOptions {
            compress_images: true,
            generate_thumbs: true,
            format: ImageOutputFormat::Avif,
            image_max_width: 2048,
            image_quality: 80,
            thumb_width: 32,
            thumb_quality: 70,
            orientation: 1,
        };
        let res = optimize_local_image(&img_root, &pub_root, "sample.png", &avif_opts).unwrap();
        assert_eq!(res.display_rel, "sample.avif");
        assert_eq!(res.thumb_rel.as_deref(), Some("sample.avif"));
        assert!(pub_root.join("image/sample.avif").is_file());
        assert!(pub_root.join("thumbs/sample.avif").is_file());

        let orig_opts = OptimizeOptions {
            format: ImageOutputFormat::Original,
            ..avif_opts
        };
        let res_orig =
            optimize_local_image(&img_root, &pub_root, "sample.png", &orig_opts).unwrap();
        assert_eq!(res_orig.display_rel, "sample.png");
        assert!(pub_root.join("image/sample.png").is_file());
        assert!(pub_root.join("thumbs/sample.png").is_file());

        let _ = fs::remove_dir_all(&base);
    }
}
