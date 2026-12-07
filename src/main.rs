use clap::{Parser, Subcommand};
use colored::*;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

mod builtin_template;
mod command;
mod config;
mod image;
mod parser;
mod render;
mod server;

#[derive(Parser, Debug)]
#[command(name = "blog-cli", version, about = "静态摄影博客生成工具")]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// 构建静态摄影博客站点（默认命令）
    Build {
        /// 配置文件路径（默认自动查找 config.json / config.yml / config.yaml）
        #[arg(short, long)]
        config: Option<PathBuf>,
        /// 输出目录（默认 public）
        #[arg(short, long, default_value = config::PUBLIC_PATH)]
        output: PathBuf,
        /// 本地图片目录（默认 image）
        #[arg(short, long, default_value = config::IMAGE_PATH)]
        image_dir: PathBuf,
        /// 模板目录（默认自动检测 ./template，不存在时使用内置默认主题）
        #[arg(short, long)]
        template_dir: Option<PathBuf>,
        /// 跳过缩略图生成，直接使用原图
        #[arg(long)]
        no_thumbs: bool,
    },
    /// 初始化示例配置文件与 image 目录
    Init {
        /// 输出配置文件路径（默认 config.json）
        #[arg(short, long, default_value = "config.json")]
        output: PathBuf,
        /// 博客标题
        #[arg(short, long, default_value = "My Photography Blog")]
        title: String,
        /// 同时导出内置默认主题到 template/ 目录以便自定义
        #[arg(long)]
        with_template: bool,
        /// 强制覆盖已有配置文件
        #[arg(short, long)]
        force: bool,
    },
    /// 扫描本地 image 目录并生成配置文件
    Scan {
        /// 本地图片目录（默认 image）
        #[arg(short, long, default_value = config::IMAGE_PATH)]
        image_dir: PathBuf,
        /// 输出配置文件路径（默认 config.json）
        #[arg(short, long, default_value = "config.json")]
        output: PathBuf,
        /// 博客标题
        #[arg(short, long, default_value = "My Photography Blog")]
        title: String,
        /// 强制覆盖已有配置文件
        #[arg(short, long)]
        force: bool,
    },
    /// 启动本地静态文件预览服务器
    Serve {
        /// 静态站点目录（默认 public）
        #[arg(short, long, default_value = config::PUBLIC_PATH)]
        dir: PathBuf,
        /// 监听端口
        #[arg(short, long, default_value_t = 8080)]
        port: u16,
        /// 启动前先执行一次构建
        #[arg(short, long)]
        build: bool,
        /// 自动在默认浏览器中打开预览地址
        #[arg(short, long)]
        open: bool,
    },
}

fn resolve_template_dir(explicit: Option<&Path>) -> Result<Option<PathBuf>, String> {
    if let Some(dir) = explicit {
        let index_tpl = dir.join("index.html");
        if !index_tpl.is_file() {
            return Err(format!("指定的模板文件不存在: {}", index_tpl.display()));
        }
        return Ok(Some(dir.to_path_buf()));
    }

    let local_default = Path::new(config::TEMPLATE_DIR);
    if local_default.join("index.html").is_file() {
        Ok(Some(local_default.to_path_buf()))
    } else {
        Ok(None)
    }
}

fn run_build(
    config_path: Option<&Path>,
    output_dir: &Path,
    image_dir: &Path,
    template_dir: Option<&Path>,
    no_thumbs: bool,
) -> Result<(), String> {
    let resolved_tpl = resolve_template_dir(template_dir)?;

    let start = Instant::now();
    let mut gallery = config::read_config_from_path(config_path, image_dir)?;

    command::prepare_public_dir(output_dir)?;

    let opts = parser::ParseOptions {
        image_root: image_dir.to_path_buf(),
        public_root: output_dir.to_path_buf(),
        generate_thumbs: !no_thumbs,
    };
    parser::parse_gallery(&mut gallery, &opts);

    let mut renderer = render::Renderer::init(resolved_tpl.as_deref(), output_dir.to_path_buf())?;
    renderer.collect_galleries(&gallery);
    let page_count = renderer.render_all()?;
    let has_sitemap = renderer.render_sitemap(&gallery)?;

    command::copy_static_assets(resolved_tpl.as_deref(), image_dir, output_dir)?;

    let elapsed = start.elapsed().as_secs_f32();
    println!(
        "{} 构建完成: 生成 {} 个页面{}，耗时 {:.2}s -> {}",
        "✅".green(),
        page_count,
        if has_sitemap { " + sitemap.xml" } else { "" },
        elapsed,
        output_dir.display()
    );
    Ok(())
}

fn run_init(output: &Path, title: &str, with_template: bool, force: bool) -> Result<(), String> {
    if output.exists() && !force {
        return Err(format!(
            "配置文件 {} 已存在，如需覆盖请添加 --force",
            output.display()
        ));
    }
    let image_dir = Path::new(config::IMAGE_PATH);
    if !image_dir.exists() {
        fs::create_dir_all(image_dir)
            .map_err(|e| format!("创建 {} 目录失败: {}", image_dir.display(), e))?;
    }

    if with_template {
        let tpl_dir = Path::new(config::TEMPLATE_DIR);
        if tpl_dir.exists() && !force {
            return Err(format!(
                "模板目录 {} 已存在，如需覆盖请添加 --force",
                tpl_dir.display()
            ));
        }
        builtin_template::export_builtin_template(tpl_dir)?;
    }

    let starter = if image_dir.is_dir() {
        let scanned = config::scan_image_dir(image_dir, title)?;
        if scanned
            .children
            .as_ref()
            .map(|c| !c.is_empty())
            .unwrap_or(false)
        {
            scanned
        } else {
            starter_gallery(title)
        }
    } else {
        starter_gallery(title)
    };

    let json = serde_json::to_string_pretty(&starter)
        .map_err(|e| format!("序列化配置失败: {}", e))?;
    fs::write(output, json).map_err(|e| format!("写入 {} 失败: {}", output.display(), e))?;

    println!(
        "{} 初始化完成: 配置文件 -> {}，图片目录 -> {}/",
        "✅".green(),
        output.display(),
        image_dir.display()
    );
    println!("   接下来可将照片放入 image/，然后运行 `blog-cli serve --build --open` 预览效果。");
    Ok(())
}

fn starter_gallery(title: &str) -> config::Gallery {
    config::Gallery {
        title: title.to_string(),
        description: Some("My photography portfolio".to_string()),
        author: None,
        base_url: None,
        site_url: None,
        thumb_width: Some(config::DEFAULT_THUMB_WIDTH),
        analytics_baidu: None,
        slug: None,
        children: None,
        path: None,
        output_dir: None,
        breadcrumbs: None,
        category: "gallery".to_string(),
        extra: None,
        about: Some(config::About {
            text: "About Me".to_string(),
            url: "#".to_string(),
        }),
        cover: None,
        cover_thumb: None,
    }
}

fn run_scan(image_dir: &Path, output: &Path, title: &str, force: bool) -> Result<(), String> {
    if output.exists() && !force {
        return Err(format!(
            "目标文件 {} 已存在，如需覆盖请添加 --force",
            output.display()
        ));
    }
    let gallery = config::scan_image_dir(image_dir, title)?;
    let json = serde_json::to_string_pretty(&gallery)
        .map_err(|e| format!("序列化配置失败: {}", e))?;
    fs::write(output, json).map_err(|e| format!("写入 {} 失败: {}", output.display(), e))?;
    println!(
        "{} 已根据 {} 生成配置文件 -> {}",
        "✅".green(),
        image_dir.display(),
        output.display()
    );
    Ok(())
}

fn open_browser(url: &str) {
    let status = match std::env::consts::OS {
        "macos" => Command::new("open").arg(url).status(),
        "linux" => Command::new("xdg-open").arg(url).status(),
        "windows" => Command::new("cmd").args(["/C", "start", "", url]).status(),
        _ => return,
    };
    if let Err(e) = status {
        eprintln!("⚠️  自动打开浏览器失败: {}", e);
    }
}

fn run_serve(dir: &Path, port: u16, build: bool, open: bool) -> Result<(), String> {
    if build || !dir.exists() {
        run_build(
            None,
            dir,
            Path::new(config::IMAGE_PATH),
            None,
            false,
        )?;
    }
    if open {
        open_browser(&format!("http://127.0.0.1:{}", port));
    }
    server::serve_dir(dir, port)
}

fn main() {
    let cli = Cli::parse();
    let result = match cli.command {
        None => run_build(
            None,
            Path::new(config::PUBLIC_PATH),
            Path::new(config::IMAGE_PATH),
            None,
            false,
        ),
        Some(Commands::Build {
            config,
            output,
            image_dir,
            template_dir,
            no_thumbs,
        }) => run_build(
            config.as_deref(),
            &output,
            &image_dir,
            template_dir.as_deref(),
            no_thumbs,
        ),
        Some(Commands::Init {
            output,
            title,
            with_template,
            force,
        }) => run_init(&output, &title, with_template, force),
        Some(Commands::Scan {
            image_dir,
            output,
            title,
            force,
        }) => run_scan(&image_dir, &output, &title, force),
        Some(Commands::Serve {
            dir,
            port,
            build,
            open,
        }) => run_serve(&dir, port, build, open),
    };

    if let Err(err) = result {
        eprintln!("{} {}", "❌".red(), err.red());
        std::process::exit(1);
    }
}
