use std::fs;
use std::path::Path;

pub const INDEX_HTML: &str = include_str!("../template/index.html");
pub const FAVICON_ICO: &[u8] = include_bytes!("../template/favicon.ico");

pub const ASSETS: &[(&str, &[u8])] = &[
    (
        "css/fontawesome-all.min.css",
        include_bytes!("../template/assets/css/fontawesome-all.min.css"),
    ),
    ("css/main.css", include_bytes!("../template/assets/css/main.css")),
    (
        "css/noscript.css",
        include_bytes!("../template/assets/css/noscript.css"),
    ),
    (
        "css/images/arrow.svg",
        include_bytes!("../template/assets/css/images/arrow.svg"),
    ),
    (
        "css/images/close.svg",
        include_bytes!("../template/assets/css/images/close.svg"),
    ),
    (
        "css/images/spinner.svg",
        include_bytes!("../template/assets/css/images/spinner.svg"),
    ),
    (
        "js/breakpoints.min.js",
        include_bytes!("../template/assets/js/breakpoints.min.js"),
    ),
    (
        "js/browser.min.js",
        include_bytes!("../template/assets/js/browser.min.js"),
    ),
    (
        "js/jquery.min.js",
        include_bytes!("../template/assets/js/jquery.min.js"),
    ),
    (
        "js/jquery.poptrox.min.js",
        include_bytes!("../template/assets/js/jquery.poptrox.min.js"),
    ),
    ("js/main.js", include_bytes!("../template/assets/js/main.js")),
    ("js/util.js", include_bytes!("../template/assets/js/util.js")),
    (
        "webfonts/fa-brands-400.eot",
        include_bytes!("../template/assets/webfonts/fa-brands-400.eot"),
    ),
    (
        "webfonts/fa-brands-400.svg",
        include_bytes!("../template/assets/webfonts/fa-brands-400.svg"),
    ),
    (
        "webfonts/fa-brands-400.ttf",
        include_bytes!("../template/assets/webfonts/fa-brands-400.ttf"),
    ),
    (
        "webfonts/fa-brands-400.woff",
        include_bytes!("../template/assets/webfonts/fa-brands-400.woff"),
    ),
    (
        "webfonts/fa-brands-400.woff2",
        include_bytes!("../template/assets/webfonts/fa-brands-400.woff2"),
    ),
    (
        "webfonts/fa-regular-400.eot",
        include_bytes!("../template/assets/webfonts/fa-regular-400.eot"),
    ),
    (
        "webfonts/fa-regular-400.svg",
        include_bytes!("../template/assets/webfonts/fa-regular-400.svg"),
    ),
    (
        "webfonts/fa-regular-400.ttf",
        include_bytes!("../template/assets/webfonts/fa-regular-400.ttf"),
    ),
    (
        "webfonts/fa-regular-400.woff",
        include_bytes!("../template/assets/webfonts/fa-regular-400.woff"),
    ),
    (
        "webfonts/fa-regular-400.woff2",
        include_bytes!("../template/assets/webfonts/fa-regular-400.woff2"),
    ),
    (
        "webfonts/fa-solid-900.eot",
        include_bytes!("../template/assets/webfonts/fa-solid-900.eot"),
    ),
    (
        "webfonts/fa-solid-900.svg",
        include_bytes!("../template/assets/webfonts/fa-solid-900.svg"),
    ),
    (
        "webfonts/fa-solid-900.ttf",
        include_bytes!("../template/assets/webfonts/fa-solid-900.ttf"),
    ),
    (
        "webfonts/fa-solid-900.woff",
        include_bytes!("../template/assets/webfonts/fa-solid-900.woff"),
    ),
    (
        "webfonts/fa-solid-900.woff2",
        include_bytes!("../template/assets/webfonts/fa-solid-900.woff2"),
    ),
];

pub fn write_builtin_assets(public_root: &Path) -> Result<(), String> {
    fs::write(public_root.join("favicon.ico"), FAVICON_ICO)
        .map_err(|e| format!("写入 favicon.ico 失败: {}", e))?;

    let assets_root = public_root.join("assets");
    for (rel, bytes) in ASSETS {
        let target = assets_root.join(rel);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("创建目录 {} 失败: {}", parent.display(), e))?;
        }
        fs::write(&target, bytes)
            .map_err(|e| format!("写入内置资源 {} 失败: {}", target.display(), e))?;
    }
    Ok(())
}

pub fn export_builtin_template(template_dir: &Path) -> Result<(), String> {
    fs::create_dir_all(template_dir)
        .map_err(|e| format!("创建模板目录 {} 失败: {}", template_dir.display(), e))?;
    fs::write(template_dir.join("index.html"), INDEX_HTML.as_bytes())
        .map_err(|e| format!("写入模板 index.html 失败: {}", e))?;
    write_builtin_assets(template_dir)
}
