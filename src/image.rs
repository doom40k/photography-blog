use crate::config::{CACHE_DIR_PATH, IMAGE_PATH, THUMBS_PATH};
use exif::{self, Exif, In, Rational, Tag, Value};
use image::{DynamicImage, ImageFormat};
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::BufReader;
use std::path::{Component, Path};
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

/// Normalize a local image reference (e.g. "a1.jpg", "/image/a1.jpg", "image/foo/c.jpg")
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

pub fn supports_thumbnail(rel_path: &str) -> bool {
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

fn cache_meta_path(cache: &Path) -> std::path::PathBuf {
    let mut os = cache.as_os_str().to_os_string();
    os.push(".meta");
    std::path::PathBuf::from(os)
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

fn save_image_by_ext(img: &DynamicImage, dest: &Path) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("创建目录 {} 失败: {}", parent.display(), e))?;
    }
    let ext = dest
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    match ext.as_str() {
        "jpg" | "jpeg" => {
            let rgb = img.to_rgb8();
            rgb.save_with_format(dest, ImageFormat::Jpeg)
                .map_err(|e| format!("保存缩略图 {} 失败: {}", dest.display(), e))
        }
        "png" => img
            .save_with_format(dest, ImageFormat::Png)
            .map_err(|e| format!("保存缩略图 {} 失败: {}", dest.display(), e)),
        "webp" => {
            if img.color().has_alpha() {
                img.to_rgba8()
                    .save_with_format(dest, ImageFormat::WebP)
                    .map_err(|e| format!("保存缩略图 {} 失败: {}", dest.display(), e))
            } else {
                img.to_rgb8()
                    .save_with_format(dest, ImageFormat::WebP)
                    .map_err(|e| format!("保存缩略图 {} 失败: {}", dest.display(), e))
            }
        }
        _ => img
            .save(dest)
            .map_err(|e| format!("保存缩略图 {} 失败: {}", dest.display(), e)),
    }
}

/// Generate a thumbnail for `image_root/rel_path` into `public_root/thumbs/rel_path`,
/// using `.blog-cache/thumbs/w{max_width}/rel_path` for incremental builds.
pub fn ensure_thumbnail(
    image_root: &Path,
    public_root: &Path,
    rel_path: &str,
    max_width: u32,
    orientation: u32,
) -> Result<bool, String> {
    if !supports_thumbnail(rel_path) {
        return Ok(false);
    }

    let src_path = image_root.join(rel_path);
    let dest_path = public_root.join(THUMBS_PATH).join(rel_path);
    let cache_path = Path::new(CACHE_DIR_PATH)
        .join(format!("w{}_o{}", max_width, orientation))
        .join(rel_path);

    if is_cache_fresh(&src_path, &cache_path) {
        if let Some(parent) = dest_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("创建目录 {} 失败: {}", parent.display(), e))?;
        }
        if fs::copy(&cache_path, &dest_path).is_ok() {
            return Ok(true);
        }
    }

    let img = image::open(&src_path)
        .map_err(|e| format!("解码图片 {} 失败: {}", src_path.display(), e))?;
    let oriented = apply_orientation(img, orientation);
    let (w, h) = (oriented.width(), oriented.height());
    let resized = if w > max_width || h > max_width {
        oriented.thumbnail(max_width, max_width)
    } else {
        oriented
    };

    if let Some(parent) = dest_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("创建目录 {} 失败: {}", parent.display(), e))?;
    }

    if save_image_by_ext(&resized, &cache_path).is_ok() {
        if let Some(fp) = cache_fingerprint(&src_path) {
            let _ = fs::write(cache_meta_path(&cache_path), fp);
        }
        if fs::copy(&cache_path, &dest_path).is_ok() {
            return Ok(true);
        }
    }

    save_image_by_ext(&resized, &dest_path)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let root = Path::new("image");
        assert_eq!(
            resolve_local_image_rel("a1.jpg", root).as_deref(),
            Some("a1.jpg")
        );
        assert_eq!(
            resolve_local_image_rel("/image/a1.jpg", root).as_deref(),
            Some("a1.jpg")
        );
        assert_eq!(
            resolve_local_image_rel("image/foo/c.jpg", root).as_deref(),
            Some("foo/c.jpg")
        );
        assert_eq!(
            resolve_local_image_rel("./a1.jpg", root).as_deref(),
            Some("a1.jpg")
        );
        assert_eq!(
            resolve_local_image_rel("./image/foo/c.jpg", root).as_deref(),
            Some("foo/c.jpg")
        );
        assert_eq!(resolve_local_image_rel("../Cargo.toml", root), None);
        assert_eq!(
            resolve_local_image_rel("https://example.com/a.jpg", root),
            None
        );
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
}
