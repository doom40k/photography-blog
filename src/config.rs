use crate::image::ExifInfo;
use clap::ValueEnum;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::path::{Path, PathBuf};

pub const TEMPLATE_DIR: &str = "template";
pub const PUBLIC_PATH: &str = "public";
pub const IMAGE_PATH: &str = "image";
pub const THUMBS_PATH: &str = "thumbs";
pub const CACHE_DIR_PATH: &str = ".blog-cache/thumbs";
pub const CACHE_IMAGES_PATH: &str = ".blog-cache/images";
pub const DEFAULT_THUMB_WIDTH: u32 = 800;
pub const DEFAULT_IMAGE_MAX_WIDTH: u32 = 2048;
pub const DEFAULT_AVIF_IMAGE_QUALITY: u8 = 80;
pub const DEFAULT_AVIF_THUMB_QUALITY: u8 = 70;
pub const DEFAULT_JPEG_IMAGE_QUALITY: u8 = 86;
pub const DEFAULT_JPEG_THUMB_QUALITY: u8 = 78;

#[derive(Debug, Deserialize, Serialize, Clone, Copy, PartialEq, Eq, ValueEnum, Default)]
#[serde(rename_all = "lowercase")]
pub enum ImageOutputFormat {
    #[default]
    Avif,
    Original,
}

const DEFAULT_CONFIG_CANDIDATES: &[&str] = &["config.json", "config.yml", "config.yaml"];
const SUPPORTED_IMAGE_EXTS: &[&str] = &["jpg", "jpeg", "png", "gif", "webp"];
const UNSUPPORTED_CAMERA_EXTS: &[&str] = &["heic", "heif", "raw", "arw", "cr2", "cr3", "nef", "dng"];

#[derive(Debug, Deserialize, Serialize, Clone, PartialEq)]
pub struct Breadcrumb {
    pub title: String,
    pub path: String,
    pub current: bool,
}

#[derive(Debug, Deserialize, Serialize, Clone, PartialEq)]
pub struct IMAGE {
    pub title: String,
    pub exif: Option<ExifInfo>,
    pub url: String,
}

#[derive(Debug, Deserialize, Serialize, Clone, Default, PartialEq)]
pub struct Extra {
    #[serde(default)]
    pub image_exif_query_suffix: String,
    #[serde(default)]
    pub image_style_suffix: String,
}

#[derive(Debug, Deserialize, Serialize, Clone, PartialEq)]
pub struct About {
    pub text: String,
    pub url: String,
}

fn default_gallery() -> String {
    "gallery".to_string()
}

fn default_photo() -> String {
    "photo".to_string()
}

#[derive(Debug, Deserialize, Serialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Gallery {
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub site_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thumb_width: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thumb_quality: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_max_width: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_quality: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_format: Option<ImageOutputFormat>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub analytics_baidu: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slug: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub children: Option<Vec<ContentType>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output_dir: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub breadcrumbs: Option<Vec<Breadcrumb>>,
    #[serde(default = "default_gallery")]
    pub category: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extra: Option<Extra>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub about: Option<About>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cover: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cover_thumb: Option<String>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
#[serde(untagged)]
pub enum ContentType {
    Gallery(Gallery),
    Photo(Photo),
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct Photo {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thumb_url: Option<String>,
    #[serde(default = "default_photo")]
    pub category: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exif: Option<ExifInfo>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extra: Option<Extra>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parsed_info: Option<IMAGE>,
}

#[derive(Debug, Deserialize, Default)]
struct AlbumMeta {
    pub title: Option<String>,
    pub description: Option<String>,
    pub cover: Option<String>,
    pub slug: Option<String>,
    pub extra: Option<Extra>,
}

/// Resolve the config file path to load.
pub fn resolve_config_path(explicit: Option<&Path>) -> Option<PathBuf> {
    if let Some(p) = explicit {
        return Some(p.to_path_buf());
    }
    DEFAULT_CONFIG_CANDIDATES
        .iter()
        .map(PathBuf::from)
        .find(|p| p.exists())
}

fn is_yaml_path(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .as_deref(),
        Some("yml") | Some("yaml")
    )
}

pub fn read_config_from_path(explicit: Option<&Path>, image_root: &Path) -> Result<Gallery, String> {
    let resolved = resolve_config_path(explicit);
    let Some(config_path) = resolved else {
        if explicit.is_none() && image_root.is_dir() {
            println!(
                "ℹ️  未找到配置文件，已自动扫描 {} 目录生成站点（可运行 `blog-cli scan` 导出为 config.json）",
                image_root.display()
            );
            return scan_image_dir(image_root, "My Photography Blog");
        }
        return Err(
            "未找到配置文件（config.json / config.yml / config.yaml），请先运行 `blog-cli init` 或创建 `image/` 目录"
                .to_string(),
        );
    };

    if !config_path.exists() {
        return Err(format!("配置文件不存在: {}", config_path.display()));
    }

    let file = File::open(&config_path)
        .map_err(|e| format!("无法打开配置文件 {}: {}", config_path.display(), e))?;

    let mut gallery: Gallery = if is_yaml_path(&config_path) {
        serde_yaml::from_reader(file)
            .map_err(|e| format!("解析配置文件 {} 失败: {}", config_path.display(), e))?
    } else {
        serde_json::from_reader(file)
            .map_err(|e| format!("解析配置文件 {} 失败: {}", config_path.display(), e))?
    };

    // If children is omitted in config, auto-scan local `image/` directory if present.
    if gallery.children.is_none() && image_root.is_dir() {
        let scanned = scan_image_dir(image_root, &gallery.title)?;
        gallery.children = scanned.children;
        if gallery.cover.is_none() {
            gallery.cover = scanned.cover;
        }
    }

    Ok(gallery)
}

fn is_unsupported_camera_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|ext| UNSUPPORTED_CAMERA_EXTS.contains(&ext.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

fn is_supported_image(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|ext| SUPPORTED_IMAGE_EXTS.contains(&ext.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

fn read_album_meta(dir: &Path) -> Option<AlbumMeta> {
    let json_path = dir.join("album.json");
    if json_path.is_file() {
        if let Ok(file) = File::open(&json_path) {
            if let Ok(meta) = serde_json::from_reader::<_, AlbumMeta>(file) {
                return Some(meta);
            }
        }
    }
    for name in ["album.yml", "album.yaml"] {
        let yaml_path = dir.join(name);
        if yaml_path.is_file() {
            if let Ok(file) = File::open(&yaml_path) {
                if let Ok(meta) = serde_yaml::from_reader::<_, AlbumMeta>(file) {
                    return Some(meta);
                }
            }
        }
    }
    None
}

fn pick_default_cover(children: &[ContentType]) -> Option<String> {
    for child in children {
        match child {
            ContentType::Photo(p) => return Some(p.url.clone()),
            ContentType::Gallery(g) => {
                if let Some(c) = &g.cover {
                    return Some(c.clone());
                }
            }
        }
    }
    None
}

/// Recursively scan `image_root` into a `Gallery` tree.
pub fn scan_image_dir(image_root: &Path, root_title: &str) -> Result<Gallery, String> {
    if !image_root.is_dir() {
        return Err(format!("图片目录不存在: {}", image_root.display()));
    }
    scan_dir_recursive(image_root, image_root, root_title, true)
}

fn scan_dir_recursive(
    image_root: &Path,
    dir: &Path,
    default_title: &str,
    is_root: bool,
) -> Result<Gallery, String> {
    let meta = read_album_meta(dir).unwrap_or_default();
    let title = meta.title.unwrap_or_else(|| default_title.to_string());

    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|e| format!("读取目录 {} 失败: {}", dir.display(), e))?
        .filter_map(|res| res.ok().map(|e| e.path()))
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .map(|s| !s.starts_with('.'))
                .unwrap_or(false)
        })
        .collect();

    entries.sort_by(|a, b| {
        let a_dir = a.is_dir();
        let b_dir = b.is_dir();
        b_dir.cmp(&a_dir).then_with(|| {
            a.file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_lowercase()
                .cmp(
                    &b.file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("")
                        .to_lowercase(),
                )
        })
    });

    let mut children = Vec::new();
    for entry in entries {
        if entry.is_dir() {
            let dir_name = entry
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("album")
                .to_string();
            let sub = scan_dir_recursive(image_root, &entry, &dir_name, false)?;
            let has_items = sub
                .children
                .as_ref()
                .map(|c| !c.is_empty())
                .unwrap_or(false);
            if has_items {
                children.push(ContentType::Gallery(sub));
            }
        } else if entry.is_file() && is_supported_image(&entry) {
            let rel = entry
                .strip_prefix(image_root)
                .unwrap_or(&entry)
                .to_string_lossy()
                .replace('\\', "/");
            let stem = entry
                .file_stem()
                .and_then(|n| n.to_str())
                .map(|s| s.to_string());
            children.push(ContentType::Photo(Photo {
                title: stem,
                description: None,
                url: rel,
                thumb_url: None,
                category: default_photo(),
                exif: None,
                extra: None,
                parsed_info: None,
            }));
        } else if entry.is_file() && is_unsupported_camera_file(&entry) {
            eprintln!(
                "⚠️  跳过浏览器不直接支持的图片格式: {}（建议先转为 JPG/PNG/WebP）",
                entry.display()
            );
        }
    }

    let cover = if is_root {
        meta.cover
    } else {
        meta.cover.or_else(|| pick_default_cover(&children))
    };

    Ok(Gallery {
        title,
        description: meta.description,
        author: None,
        base_url: None,
        site_url: None,
        thumb_width: None,
        thumb_quality: None,
        image_max_width: None,
        image_quality: None,
        image_format: None,
        analytics_baidu: None,
        slug: meta.slug,
        children: Some(children),
        path: None,
        output_dir: None,
        breadcrumbs: None,
        category: default_gallery(),
        extra: meta.extra,
        about: None,
        cover,
        cover_thumb: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_deserialize_photo_without_title_and_with_manual_exif() {
        let json = r#"{
            "title": "My Blog",
            "children": [
                {
                    "url": "https://example.com/a.jpg",
                    "description": "sunset",
                    "exif": {
                        "focal": "35",
                        "iso": "100",
                        "shutter": "1/1000",
                        "aperture": "1.8"
                    }
                },
                {
                    "title": "Sub Album",
                    "cover": "cover.jpg",
                    "children": []
                }
            ]
        }"#;

        let g: Gallery = serde_json::from_str(json).expect("should parse valid config");
        let children = g.children.unwrap();
        assert_eq!(children.len(), 2);
        match &children[0] {
            ContentType::Photo(p) => {
                assert_eq!(p.title, None);
                assert_eq!(p.description.as_deref(), Some("sunset"));
                let ex = p.exif.as_ref().unwrap();
                assert_eq!(ex.focal.as_deref(), Some("35"));
                assert!(!ex.parsed);
            }
            _ => panic!("expected Photo"),
        }
        match &children[1] {
            ContentType::Gallery(sub) => {
                assert_eq!(sub.title, "Sub Album");
            }
            _ => panic!("expected Gallery"),
        }
    }
}
