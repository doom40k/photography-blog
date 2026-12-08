use crate::builtin_template;
use crate::config::IMAGE_PATH;
use std::fs;
use std::path::Path;

fn should_skip_file(name: &str, skip_album_meta: bool) -> bool {
    if name.starts_with('.') {
        return true;
    }
    if skip_album_meta
        && matches!(
            name,
            "album.json" | "album.yml" | "album.yaml"
        )
    {
        return true;
    }
    false
}

/// Recursively copy directory `src` into `dst` using pure Rust stdlib.
pub fn copy_dir_all(src: &Path, dst: &Path, skip_album_meta: bool) -> Result<(), String> {
    if !src.exists() {
        return Ok(());
    }
    fs::create_dir_all(dst)
        .map_err(|e| format!("创建目录 {} 失败: {}", dst.display(), e))?;

    let entries =
        fs::read_dir(src).map_err(|e| format!("读取目录 {} 失败: {}", src.display(), e))?;

    for entry in entries {
        let entry = entry.map_err(|e| format!("遍历目录 {} 失败: {}", src.display(), e))?;
        let file_name = entry.file_name();
        let name_str = file_name.to_string_lossy();
        if should_skip_file(&name_str, skip_album_meta) {
            continue;
        }

        let src_path = entry.path();
        let dst_path = dst.join(&file_name);
        let file_type = entry
            .file_type()
            .map_err(|e| format!("读取文件类型 {} 失败: {}", src_path.display(), e))?;

        if file_type.is_dir() {
            copy_dir_all(&src_path, &dst_path, skip_album_meta)?;
        } else if file_type.is_file() {
            fs::copy(&src_path, &dst_path).map_err(|e| {
                format!(
                    "复制文件 {} -> {} 失败: {}",
                    src_path.display(),
                    dst_path.display(),
                    e
                )
            })?;
        }
    }

    Ok(())
}

/// Remove stale build output and recreate an empty `public` directory.
pub fn prepare_public_dir(public_root: &Path) -> Result<(), String> {
    if public_root.exists() {
        fs::remove_dir_all(public_root)
            .map_err(|e| format!("清理旧输出目录 {} 失败: {}", public_root.display(), e))?;
    }
    fs::create_dir_all(public_root)
        .map_err(|e| format!("创建输出目录 {} 失败: {}", public_root.display(), e))?;
    Ok(())
}

/// Copy template static assets (or built-in fallback), favicon, and (when raw copy is requested) local images into `public_root`.
pub fn copy_static_assets(
    template_dir: Option<&Path>,
    image_root: &Path,
    public_root: &Path,
    copy_raw_images: bool,
) -> Result<(), String> {
    if let Some(tpl_dir) = template_dir {
        let assets_src = tpl_dir.join("assets");
        if assets_src.is_dir() {
            copy_dir_all(&assets_src, &public_root.join("assets"), false)?;
        } else {
            builtin_template::write_builtin_assets(public_root)?;
        }

        let favicon_src = tpl_dir.join("favicon.ico");
        if favicon_src.is_file() {
            fs::copy(&favicon_src, public_root.join("favicon.ico"))
                .map_err(|e| format!("复制 favicon.ico 失败: {}", e))?;
        } else if !public_root.join("favicon.ico").exists() {
            fs::write(public_root.join("favicon.ico"), builtin_template::FAVICON_ICO)
                .map_err(|e| format!("写入默认 favicon.ico 失败: {}", e))?;
        }
    } else {
        builtin_template::write_builtin_assets(public_root)?;
    }

    if copy_raw_images && image_root.is_dir() {
        copy_dir_all(image_root, &public_root.join(IMAGE_PATH), true)?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn test_copy_dir_all_skips_hidden_and_album_meta() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let base = std::env::temp_dir().join(format!("blog_cli_copy_test_{}", nonce));
        let src = base.join("src");
        let dst = base.join("dst");
        fs::create_dir_all(src.join("sub")).unwrap();
        fs::write(src.join(".DS_Store"), b"junk").unwrap();
        fs::write(src.join("album.json"), b"{}").unwrap();
        fs::write(src.join("a.jpg"), b"imgdata").unwrap();
        fs::write(src.join("sub/b.jpg"), b"subdata").unwrap();

        copy_dir_all(&src, &dst, true).unwrap();

        assert!(!dst.join(".DS_Store").exists());
        assert!(!dst.join("album.json").exists());
        assert!(dst.join("a.jpg").is_file());
        assert!(dst.join("sub/b.jpg").is_file());

        let _ = fs::remove_dir_all(&base);
    }
}
