use crate::builtin_template;
use crate::config::{ContentType, Gallery};
use rayon::prelude::*;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use tera::{Context, Tera};

pub fn write_html_file(public_root: &Path, output_dir: &str, content: &[u8]) -> Result<(), String> {
    let target_dir = if output_dir.is_empty() {
        public_root.to_path_buf()
    } else {
        public_root.join(output_dir)
    };
    fs::create_dir_all(&target_dir)
        .map_err(|e| format!("创建页面目录 {} 失败: {}", target_dir.display(), e))?;

    let file_path = target_dir.join("index.html");
    let mut f = File::create(&file_path)
        .map_err(|e| format!("创建文件 {} 失败: {}", file_path.display(), e))?;
    f.write_all(content)
        .map_err(|e| format!("写入文件 {} 失败: {}", file_path.display(), e))?;
    Ok(())
}

pub struct Renderer<'a> {
    instance: Tera,
    pages: Vec<(&'a str, &'a Gallery)>,
    public_root: PathBuf,
}

impl<'a> Renderer<'a> {
    pub fn init(template_dir: Option<&Path>, public_root: PathBuf) -> Result<Self, String> {
        let instance = match template_dir {
            Some(dir) => {
                let glob = format!("{}/*.html", dir.display());
                Tera::new(&glob)
                    .map_err(|e| format!("初始化模板引擎 ({}) 失败: {}", glob, e))?
            }
            None => {
                let mut tera = Tera::default();
                tera.add_raw_template("index.html", builtin_template::INDEX_HTML)
                    .map_err(|e| format!("加载内置默认模板失败: {}", e))?;
                tera
            }
        };
        Ok(Self {
            instance,
            pages: Vec::new(),
            public_root,
        })
    }

    pub fn collect_galleries(&mut self, gallery: &'a Gallery) {
        if let Some(output_dir) = &gallery.output_dir {
            self.pages.push((output_dir.as_str(), gallery));
            if let Some(children) = &gallery.children {
                for child in children {
                    if let ContentType::Gallery(sub) = child {
                        self.collect_galleries(sub);
                    }
                }
            }
        }
    }

    pub fn render_all(&self) -> Result<usize, String> {
        self.pages
            .par_iter()
            .try_for_each(|(output_dir, data)| -> Result<(), String> {
                let ctx = Context::from_serialize(data)
                    .map_err(|e| format!("构建模板上下文失败 ({}): {}", output_dir, e))?;
                let rendered = self
                    .instance
                    .render("index.html", &ctx)
                    .map_err(|e| format!("渲染模板失败 ({}): {}", output_dir, e))?;
                write_html_file(&self.public_root, output_dir, rendered.as_bytes())
            })?;

        Ok(self.pages.len())
    }

    /// Generate `sitemap.xml` when `site_url` is configured on the root gallery.
    pub fn render_sitemap(&self, root: &Gallery) -> Result<bool, String> {
        let Some(site_url) = root.site_url.as_deref() else {
            return Ok(false);
        };
        let domain = site_url.trim().trim_end_matches('/');
        if domain.is_empty() {
            return Ok(false);
        }

        let mut xml = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
        xml.push_str("<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n");
        for (_, gallery) in &self.pages {
            if let Some(path) = &gallery.path {
                let escaped = escape_xml(&format!("{}{}", domain, path));
                xml.push_str(&format!("  <url><loc>{}</loc></url>\n", escaped));
            }
        }
        xml.push_str("</urlset>\n");

        let sitemap_path = self.public_root.join("sitemap.xml");
        fs::write(&sitemap_path, xml.as_bytes())
            .map_err(|e| format!("写入 {} 失败: {}", sitemap_path.display(), e))?;
        Ok(true)
    }
}

fn escape_xml(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn test_builtin_template_renders_and_autoescapes() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let out = std::env::temp_dir().join(format!("blog_cli_render_test_{}", nonce));
        let gallery = Gallery {
            title: "<script>alert(1)</script>".to_string(),
            description: None,
            author: None,
            base_url: Some(String::new()),
            site_url: None,
            thumb_width: Some(800),
            thumb_quality: None,
            image_max_width: None,
            image_quality: None,
            image_format: None,
            analytics_baidu: None,
            slug: None,
            children: Some(vec![]),
            path: Some("/".to_string()),
            output_dir: Some(String::new()),
            breadcrumbs: Some(vec![]),
            category: "gallery".to_string(),
            extra: None,
            about: None,
            cover: None,
            cover_thumb: None,
        };

        let mut renderer = Renderer::init(None, out.clone()).unwrap();
        renderer.collect_galleries(&gallery);
        assert_eq!(renderer.render_all().unwrap(), 1);

        let html = fs::read_to_string(out.join("index.html")).unwrap();
        assert!(!html.contains("<script>alert(1)</script>"));
        assert!(html.contains("&lt;script&gt;alert(1)&lt;&#x2F;script&gt;"));

        let _ = fs::remove_dir_all(&out);
    }
}
