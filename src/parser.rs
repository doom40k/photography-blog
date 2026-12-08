use crate::config::{
    Breadcrumb, ContentType, Extra, Gallery, ImageOutputFormat, DEFAULT_AVIF_IMAGE_QUALITY,
    DEFAULT_AVIF_THUMB_QUALITY, DEFAULT_IMAGE_MAX_WIDTH, DEFAULT_JPEG_IMAGE_QUALITY,
    DEFAULT_JPEG_THUMB_QUALITY, DEFAULT_THUMB_WIDTH, IMAGE, IMAGE_PATH,
};
use crate::image::{
    encode_url_segments, get_exif_from_image, is_remote_url, merge_exif, optimize_local_image,
    resolve_local_image_rel, thumb_public_url, ExifInfo, OptimizeOptions, OptimizedImageResult,
};
use colored::*;
use rayon::prelude::*;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;
use urlencoding::encode;

#[derive(Debug, Clone)]
pub struct ParseOptions {
    pub image_root: std::path::PathBuf,
    pub public_root: std::path::PathBuf,
    pub compress_images: bool,
    pub generate_thumbs: bool,
    pub image_format: Option<ImageOutputFormat>,
    pub image_max_width: Option<u32>,
    pub image_quality: Option<u8>,
}

impl Default for ParseOptions {
    fn default() -> Self {
        Self {
            image_root: Path::new(IMAGE_PATH).to_path_buf(),
            public_root: Path::new(crate::config::PUBLIC_PATH).to_path_buf(),
            compress_images: true,
            generate_thumbs: true,
            image_format: None,
            image_max_width: None,
            image_quality: None,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct CompressionSummary {
    pub image_count: usize,
    pub total_src_bytes: u64,
    pub total_display_bytes: u64,
    pub total_thumb_bytes: u64,
}

pub fn normalize_base_url(raw: Option<&str>) -> String {
    let trimmed = raw.unwrap_or("").trim().trim_matches('/');
    if trimmed.is_empty() {
        String::new()
    } else {
        format!("/{}", trimmed)
    }
}

pub fn sanitize_path_segment(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .map(|c| match c {
            '/' | '\\' | '\0' => '-',
            c if c.is_control() => '-',
            c => c,
        })
        .collect();
    let trimmed = cleaned.trim_matches(|c| c == '.' || c == ' ');
    if trimmed.is_empty() {
        "album".to_string()
    } else {
        trimmed.to_string()
    }
}

fn build_gallery_url(base_url: &str, disk_segments: &[String]) -> String {
    let mut parts: Vec<String> = Vec::new();
    let base_trimmed = base_url.trim_matches('/');
    if !base_trimmed.is_empty() {
        for seg in base_trimmed.split('/').filter(|s| !s.is_empty()) {
            parts.push(encode(seg).into_owned());
        }
    }
    for seg in disk_segments {
        parts.push(encode(seg).into_owned());
    }
    if parts.is_empty() {
        "/".to_string()
    } else {
        format!("/{}/", parts.join("/"))
    }
}

#[derive(Clone)]
struct InheritedContext {
    base_url: String,
    site_url: Option<String>,
    author: Option<String>,
    analytics_baidu: Option<String>,
    thumb_width: u32,
    extra: Option<Extra>,
    about: Option<crate::config::About>,
}

fn pick_fallback_cover(children: &[ContentType]) -> Option<String> {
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

/// Pass 1: resolve gallery paths, breadcrumbs, inherited metadata, and collect unique local images.
fn prepare_tree(
    gallery: &mut Gallery,
    disk_segments: &[String],
    parent_breadcrumbs: &[Breadcrumb],
    inherited: &InheritedContext,
    image_root: &Path,
    local_images: &mut HashMap<String, u32>,
    missing_images: &mut BTreeSet<String>,
) {
    let ctx = InheritedContext {
        base_url: inherited.base_url.clone(),
        site_url: gallery
            .site_url
            .clone()
            .or_else(|| inherited.site_url.clone()),
        author: gallery.author.clone().or_else(|| inherited.author.clone()),
        analytics_baidu: gallery
            .analytics_baidu
            .clone()
            .or_else(|| inherited.analytics_baidu.clone()),
        thumb_width: gallery.thumb_width.unwrap_or(inherited.thumb_width),
        extra: gallery.extra.clone().or_else(|| inherited.extra.clone()),
        about: gallery.about.clone().or_else(|| inherited.about.clone()),
    };

    gallery.base_url = Some(ctx.base_url.clone());
    gallery.site_url = ctx.site_url.clone();
    gallery.author = ctx.author.clone();
    gallery.analytics_baidu = ctx.analytics_baidu.clone();
    gallery.thumb_width = Some(ctx.thumb_width);
    gallery.extra = ctx.extra.clone();
    gallery.about = ctx.about.clone();

    let output_dir = disk_segments.join("/");
    let gallery_url = build_gallery_url(&ctx.base_url, disk_segments);
    gallery.output_dir = Some(output_dir);
    gallery.path = Some(gallery_url.clone());

    let mut breadcrumbs = parent_breadcrumbs.to_vec();
    for b in &mut breadcrumbs {
        b.current = false;
    }
    breadcrumbs.push(Breadcrumb {
        title: gallery.title.clone(),
        path: gallery_url,
        current: true,
    });
    gallery.breadcrumbs = Some(breadcrumbs.clone());

    if let Some(children) = &mut gallery.children {
        let mut used_segments: HashSet<String> = HashSet::new();
        if disk_segments.is_empty() {
            // Reserve static asset top-level directories inside public/
            used_segments.insert("assets".to_string());
            used_segments.insert("image".to_string());
            used_segments.insert("thumbs".to_string());
        }
        for child in children.iter_mut() {
            match child {
                ContentType::Gallery(sub) => {
                    let raw_seg = sub.slug.as_deref().unwrap_or(&sub.title);
                    let base_seg = sanitize_path_segment(raw_seg);
                    let mut unique_seg = base_seg.clone();
                    let mut idx = 2usize;
                    while !used_segments.insert(unique_seg.to_ascii_lowercase()) {
                        unique_seg = format!("{}-{}", base_seg, idx);
                        idx += 1;
                    }
                    let mut child_segments = disk_segments.to_vec();
                    child_segments.push(unique_seg);
                    prepare_tree(
                        sub,
                        &child_segments,
                        &breadcrumbs,
                        &ctx,
                        image_root,
                        local_images,
                        missing_images,
                    );
                }
                ContentType::Photo(photo) => {
                    if photo.extra.is_none() {
                        photo.extra = ctx.extra.clone();
                    }
                    if let Some(rel) = resolve_local_image_rel(&photo.url, image_root) {
                        local_images
                            .entry(rel)
                            .and_modify(|w| *w = (*w).max(ctx.thumb_width))
                            .or_insert(ctx.thumb_width);
                    } else if !is_remote_url(&photo.url) {
                        missing_images.insert(photo.url.clone());
                    }
                }
            }
        }
        if !disk_segments.is_empty() && gallery.cover.is_none() {
            gallery.cover = pick_fallback_cover(children);
        }
    }

    if let Some(cover_raw) = &gallery.cover {
        if let Some(rel) = resolve_local_image_rel(cover_raw, image_root) {
            local_images
                .entry(rel)
                .and_modify(|w| *w = (*w).max(ctx.thumb_width))
                .or_insert(ctx.thumb_width);
        } else if !is_remote_url(cover_raw) {
            missing_images.insert(cover_raw.clone());
        }
    }
}

struct ProcessedImage {
    exif: ExifInfo,
    optimized: Option<OptimizedImageResult>,
}

/// Pass 3: populate resolved URLs, thumbnail URLs, and merged EXIF info across the tree.
fn apply_processed_images(
    gallery: &mut Gallery,
    image_root: &Path,
    base_url: &str,
    processed: &HashMap<String, ProcessedImage>,
) {
    if let Some(cover_raw) = &gallery.cover {
        if let Some(rel) = resolve_local_image_rel(cover_raw, image_root) {
            let (display_rel, thumb_rel) = match processed.get(&rel).and_then(|p| p.optimized.as_ref()) {
                Some(opt) => (opt.display_rel.as_str(), opt.thumb_rel.as_deref()),
                None => (rel.as_str(), None),
            };
            let public_cover = encode_url_segments(base_url, IMAGE_PATH, display_rel);
            let thumb_cover = thumb_rel
                .map(|t| thumb_public_url(base_url, t))
                .unwrap_or_else(|| public_cover.clone());
            gallery.cover = Some(public_cover);
            gallery.cover_thumb = Some(thumb_cover);
        } else {
            gallery.cover_thumb = Some(cover_raw.clone());
        }
    }

    if let Some(children) = &mut gallery.children {
        for child in children.iter_mut() {
            match child {
                ContentType::Gallery(sub) => {
                    apply_processed_images(sub, image_root, base_url, processed);
                }
                ContentType::Photo(photo) => {
                    let raw_url = photo.url.clone();
                    if let Some(rel) = resolve_local_image_rel(&raw_url, image_root) {
                        let (auto_exif, display_rel, thumb_rel) = match processed.get(&rel) {
                            Some(p) => (
                                p.exif.clone(),
                                p.optimized
                                    .as_ref()
                                    .map(|o| o.display_rel.as_str())
                                    .unwrap_or(rel.as_str()),
                                p.optimized.as_ref().and_then(|o| o.thumb_rel.as_deref()),
                            ),
                            None => (ExifInfo::default(), rel.as_str(), None),
                        };
                        let public_url = encode_url_segments(base_url, IMAGE_PATH, display_rel);
                        let thumb_url = thumb_rel
                            .map(|t| thumb_public_url(base_url, t))
                            .unwrap_or_else(|| public_url.clone());
                        let merged = merge_exif(Some(auto_exif), photo.exif.clone());
                        let title = photo
                            .title
                            .clone()
                            .unwrap_or_else(|| crate::image::extract_file_name(&raw_url));
                        photo.url = public_url.clone();
                        photo.thumb_url = Some(thumb_url);
                        photo.parsed_info = Some(IMAGE {
                            title,
                            exif: merged,
                            url: public_url,
                        });
                    } else {
                        let merged = merge_exif(None, photo.exif.clone());
                        let title = photo
                            .title
                            .clone()
                            .unwrap_or_else(|| crate::image::extract_file_name(&raw_url));
                        photo.thumb_url = Some(raw_url.clone());
                        photo.parsed_info = Some(IMAGE {
                            title,
                            exif: merged,
                            url: raw_url,
                        });
                    }
                }
            }
        }
    }
}

/// Parse gallery tree, extract EXIF in parallel, compress display images, and generate thumbnails.
pub fn parse_gallery(gallery: &mut Gallery, opts: &ParseOptions) -> CompressionSummary {
    let base_url = normalize_base_url(gallery.base_url.as_deref());
    let thumb_width = gallery.thumb_width.unwrap_or(DEFAULT_THUMB_WIDTH);
    let format = opts
        .image_format
        .or(gallery.image_format)
        .unwrap_or_default();
    let image_max_width = opts
        .image_max_width
        .or(gallery.image_max_width)
        .unwrap_or(DEFAULT_IMAGE_MAX_WIDTH);
    let image_quality = opts
        .image_quality
        .or(gallery.image_quality)
        .unwrap_or(match format {
            ImageOutputFormat::Avif => DEFAULT_AVIF_IMAGE_QUALITY,
            ImageOutputFormat::Original => DEFAULT_JPEG_IMAGE_QUALITY,
        });
    let thumb_quality = gallery.thumb_quality.unwrap_or(match format {
        ImageOutputFormat::Avif => DEFAULT_AVIF_THUMB_QUALITY,
        ImageOutputFormat::Original => DEFAULT_JPEG_THUMB_QUALITY,
    });

    let inherited = InheritedContext {
        base_url: base_url.clone(),
        site_url: gallery.site_url.clone(),
        author: gallery.author.clone(),
        analytics_baidu: gallery.analytics_baidu.clone(),
        thumb_width,
        extra: gallery.extra.clone(),
        about: gallery.about.clone(),
    };

    let mut local_images = HashMap::new();
    let mut missing_images = BTreeSet::new();
    prepare_tree(
        gallery,
        &[],
        &[],
        &inherited,
        &opts.image_root,
        &mut local_images,
        &mut missing_images,
    );

    for missing in &missing_images {
        eprintln!(
            "{}",
            format!(
                "⚠️  未找到本地图片: \"{}\"（请确认文件存在于 {}/ 目录中，或使用完整 http/https 链接）",
                missing,
                opts.image_root.display()
            )
            .yellow()
        );
    }

    let image_list: Vec<(String, u32)> = local_images.into_iter().collect();
    let processed: HashMap<String, ProcessedImage> = image_list
        .par_iter()
        .map(|(rel, tw)| {
            let src_path = opts.image_root.join(rel);
            let exif = get_exif_from_image(&src_path);
            let optimized = if opts.compress_images || opts.generate_thumbs {
                let opt_cfg = OptimizeOptions {
                    compress_images: opts.compress_images,
                    generate_thumbs: opts.generate_thumbs,
                    format,
                    image_max_width,
                    image_quality,
                    thumb_width: *tw,
                    thumb_quality,
                    orientation: exif.orientation,
                };
                match optimize_local_image(&opts.image_root, &opts.public_root, rel, &opt_cfg) {
                    Ok(res) => Some(res),
                    Err(err) => {
                        eprintln!("⚠️  图片优化失败 ({}): {}", rel, err);
                        None
                    }
                }
            } else {
                None
            };
            (rel.clone(), ProcessedImage { exif, optimized })
        })
        .collect();

    let mut summary = CompressionSummary::default();
    for item in processed.values() {
        if let Some(opt) = &item.optimized {
            summary.image_count += 1;
            summary.total_src_bytes += opt.src_bytes;
            summary.total_display_bytes += opt.display_bytes;
            summary.total_thumb_bytes += opt.thumb_bytes;
        }
    }

    apply_processed_images(gallery, &opts.image_root, &base_url, &processed);
    summary
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Gallery, Photo};

    fn make_empty_gallery(title: &str) -> Gallery {
        Gallery {
            title: title.to_string(),
            description: None,
            author: None,
            base_url: None,
            site_url: None,
            thumb_width: None,
            thumb_quality: None,
            image_max_width: None,
            image_quality: None,
            image_format: None,
            analytics_baidu: None,
            slug: None,
            children: Some(vec![]),
            path: None,
            output_dir: None,
            breadcrumbs: None,
            category: "gallery".to_string(),
            extra: None,
            about: None,
            cover: None,
            cover_thumb: None,
        }
    }

    #[test]
    fn test_paths_and_breadcrumbs_without_slash_encoding() {
        let mut child2 = make_empty_gallery("中文 相册");
        child2.children = Some(vec![ContentType::Photo(Photo {
            title: Some("p1".to_string()),
            description: None,
            url: "https://example.com/1.jpg".to_string(),
            thumb_url: None,
            category: "photo".to_string(),
            exif: None,
            extra: None,
            parsed_info: None,
        })]);

        let mut child1 = make_empty_gallery("album1");
        child1.children = Some(vec![ContentType::Gallery(child2)]);

        let mut root = make_empty_gallery("索尼大法");
        root.children = Some(vec![ContentType::Gallery(child1)]);

        let opts = ParseOptions {
            compress_images: false,
            generate_thumbs: false,
            ..Default::default()
        };
        parse_gallery(&mut root, &opts);

        assert_eq!(root.path.as_deref(), Some("/"));
        assert_eq!(root.output_dir.as_deref(), Some(""));
        let root_bc = root.breadcrumbs.as_ref().unwrap();
        assert_eq!(root_bc.len(), 1);
        assert_eq!(root_bc[0].path, "/");
        assert!(root_bc[0].current);

        let child1 = match &root.children.as_ref().unwrap()[0] {
            ContentType::Gallery(g) => g,
            _ => panic!("expected gallery"),
        };
        assert_eq!(child1.path.as_deref(), Some("/album1/"));
        assert_eq!(child1.output_dir.as_deref(), Some("album1"));

        let child2 = match &child1.children.as_ref().unwrap()[0] {
            ContentType::Gallery(g) => g,
            _ => panic!("expected gallery"),
        };
        assert_eq!(
            child2.path.as_deref(),
            Some("/album1/%E4%B8%AD%E6%96%87%20%E7%9B%B8%E5%86%8C/")
        );
        assert_eq!(child2.output_dir.as_deref(), Some("album1/中文 相册"));
        let bc2 = child2.breadcrumbs.as_ref().unwrap();
        assert_eq!(bc2.len(), 3);
        assert_eq!(bc2[0].path, "/");
        assert!(!bc2[0].current);
        assert_eq!(bc2[1].path, "/album1/");
        assert!(!bc2[1].current);
        assert!(bc2[2].current);
    }

    #[test]
    fn test_base_url_prefixing() {
        let mut root = make_empty_gallery("Blog");
        root.base_url = Some("/photo/".to_string());
        root.children = Some(vec![ContentType::Gallery(make_empty_gallery("sub"))]);

        let opts = ParseOptions {
            compress_images: false,
            generate_thumbs: false,
            ..Default::default()
        };
        parse_gallery(&mut root, &opts);

        assert_eq!(root.path.as_deref(), Some("/photo/"));
        let sub = match &root.children.as_ref().unwrap()[0] {
            ContentType::Gallery(g) => g,
            _ => panic!("expected gallery"),
        };
        assert_eq!(sub.path.as_deref(), Some("/photo/sub/"));
    }

    #[test]
    fn test_case_insensitive_and_reserved_dir_dedup() {
        let mut root = make_empty_gallery("Root");
        root.children = Some(vec![
            ContentType::Gallery(make_empty_gallery("image")),
            ContentType::Gallery(make_empty_gallery("Travel")),
            ContentType::Gallery(make_empty_gallery("travel")),
        ]);

        let opts = ParseOptions {
            compress_images: false,
            generate_thumbs: false,
            ..Default::default()
        };
        parse_gallery(&mut root, &opts);

        let children = root.children.as_ref().unwrap();
        let g0 = match &children[0] {
            ContentType::Gallery(g) => g,
            _ => panic!("expected gallery"),
        };
        let g1 = match &children[1] {
            ContentType::Gallery(g) => g,
            _ => panic!("expected gallery"),
        };
        let g2 = match &children[2] {
            ContentType::Gallery(g) => g,
            _ => panic!("expected gallery"),
        };
        assert_eq!(g0.output_dir.as_deref(), Some("image-2"));
        assert_eq!(g1.output_dir.as_deref(), Some("Travel"));
        assert_eq!(g2.output_dir.as_deref(), Some("travel-2"));
    }
}
