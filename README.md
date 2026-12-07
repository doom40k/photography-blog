# 摄影博客静态站点生成工具（blog-cli）

一个用 Rust 编写的轻量级静态摄影博客生成器：把照片放进文件夹即可直接生成响应式画廊网站，支持自动生成缩略图、提取 EXIF 拍摄参数、多级相册与内置本地预览。

> 默认主题基于 HTML5 UP [Multiverse](https://html5up.net/multiverse) 改造 · [在线演示](http://i.883884.xyz)

## 安装

### Homebrew（macOS，推荐）

```bash
brew install doom40k/tools/blog-cli
```

或先添加 tap 再安装 / 升级：

```bash
brew tap doom40k/tools
brew install blog-cli
# 后续升级
brew upgrade blog-cli
```

> `blog-cli` 已内置默认主题资源，安装后可在任意目录直接运行，无需手动复制 `template/` 文件夹。

### 从 Releases 下载或源码编译

- 在 [GitHub Releases](https://github.com/doom40k/photography-blog/releases) 下载对应平台二进制压缩包；
- 或克隆仓库后执行 `cargo install --path .`。

## 界面预览

![桌面端预览](screenshots/pc.png)
![移动端预览](screenshots/mobile.png)

---

## 核心特性

- **零配置开箱即用**：直接扫描 `image/` 目录层级生成多级相册，无需手写冗长配置
- **自动缩略图与方向矫正**：构建期并行生成网格缩略图（默认最大边 `800px`），按 EXIF Orientation 自动纠正竖拍旋转；点击灯箱查看原图
- **EXIF 拍摄参数展示**：本地照片自动读取焦距（`focal`）、`ISO`、快门（`shutter`）、光圈（`aperture`）；也支持七牛云 CDN `?exif` 或手动覆盖
- **增量缓存，秒级重建**：缩略图结果缓存于 `.blog-cache/`，未修改的图片跳过重复压缩
- **内置本地预览服务器**：`blog-cli serve --build --open` 一条命令完成构建、启动服务与浏览器打开
- **灵活部署**：支持 `JSON` / `YAML` 配置、子路径 `base_url`（适配 GitHub Pages）以及 `sitemap.xml` 自动生成

---

## 快速开始

### 1. 准备照片目录

将照片放入项目根目录的 `image/` 文件夹（支持 `jpg` / `jpeg` / `png` / `gif` / `webp`），子目录会自动成为子相册：

```text
image/
├── a1.jpg
├── b.jpg
└── 川西行/
    ├── album.json        # 可选：补充该相册的标题、描述、封面或 URL slug
    ├── cover.jpg
    └── 01.jpg
```

可选的 `album.json`（也支持 `album.yml` / `album.yaml`）示例：

```json
{
  "title": "川西行",
  "description": "2026 年秋",
  "cover": "cover.jpg",
  "slug": "western-sichuan"
}
```

### 2. 构建并本地预览

```bash
blog-cli serve --build --open
```

执行后会自动：
1. 若当前目录没有配置文件，自动扫描 `image/` 生成相册树；
2. 未放置本地 `template/` 目录时，自动使用内置默认主题；
3. 提取 EXIF、并行生成缩略图并渲染静态页面到 `public/`；
4. 启动 `http://127.0.0.1:8080` 并自动打开浏览器预览。

> 如果想把扫描结果导出成配置文件以便精细编辑（如调整排序、加入图床外链或设置 `About` 链接），运行 `blog-cli scan` 即可生成 `config.json`；如果是全新空目录起步，可运行 `blog-cli init`（加 `--with-template` 可同时导出主题文件到 `template/`）。

---

## CLI 命令速查

直接运行 `blog-cli`（不带子命令）等价于 `blog-cli build`。

| 命令 | 说明 | 常用选项 |
| :--- | :--- | :--- |
| `blog-cli build` | 构建静态站点到 `public/` | `-c/--config <路径>`、`-o/--output <目录>`、`-i/--image-dir <目录>`、`-t/--template-dir <目录>`、`--no-thumbs` |
| `blog-cli serve` | 启动本地静态预览服务器 | `-d/--dir <目录>`（默认 `public`）、`-p/--port <端口>`（默认 `8080`）、`-b/--build`、`-o/--open` |
| `blog-cli scan` | 扫描 `image/` 并导出配置文件 | `-i/--image-dir <目录>`、`-o/--output <文件>`（默认 `config.json`）、`-t/--title <标题>`、`--force` |
| `blog-cli init` | 初始化示例 `config.json` 与 `image/` | `-o/--output <文件>`、`-t/--title <标题>`、`--with-template`、`--force` |

查看完整参数帮助：

```bash
blog-cli --help
blog-cli build --help
```

---

## 配置文件说明（JSON / YAML）

程序会按 `config.json` → `config.yml` → `config.yaml` 的顺序自动查找配置，也可通过 `--config` 指定路径。

### 完整示例（`config.json`）

```json
{
  "title": "我的摄影集",
  "description": "光影记录",
  "author": "Your Name",
  "base_url": "",
  "site_url": "https://example.com",
  "thumb_width": 800,
  "about": {
    "text": "关于我",
    "url": "https://example.com/about"
  },
  "children": [
    {
      "title": "街拍",
      "url": "a1.jpg",
      "description": "傍晚的光线"
    },
    {
      "title": "旅行相册",
      "slug": "travel",
      "description": "2026 出行合集",
      "cover": "foo/c.jpg",
      "children": [
        {
          "title": "雪山",
          "url": "foo/c.jpg"
        },
        {
          "title": "外链原图",
          "url": "https://cdn.example.com/photo.jpg",
          "exif": {
            "focal": "35",
            "iso": "100",
            "shutter": "1/1000",
            "aperture": "1.8"
          }
        }
      ]
    }
  ]
}
```

### 字段说明

#### 1. 相册节点（含 `children` 或作为根节点）

| 字段 | 必填 | 默认值 | 说明 |
| :--- | :--- | :--- | :--- |
| `title` | 是 | - | 页面与相册标题，默认也用于生成 URL 路径 |
| `children` | 否 | 自动扫描 `image/` | 子节点数组（可嵌套子相册或图片）；根节点省略时自动扫描 `image/` |
| `description` | 否 | - | 页面 `<meta description>` 与相册说明 |
| `cover` | 否 | 首个子项封面 | 相册封面图路径或外链 URL |
| `slug` | 否 | 使用 `title` | 自定义 URL 路径段（适合中文标题想用英文短链的场景） |
| `about` | 否 | 继承父级 | 导航栏右上角链接，包含 `text` 与 `url` |
| `extra` | 否 | 继承父级 | CDN 图床 EXIF 接口配置（见下文） |
| `base_url` | 否 | `""` | 子路径部署前缀（仅根节点配置，例如 `"/photo"`） |
| `site_url` | 否 | - | 站点完整域名（例如 `"https://example.com"`），配置后自动生成 `public/sitemap.xml` |
| `thumb_width` | 否 | `800` | 缩略图最长边像素（可被子相册覆盖） |
| `author` | 否 | 继承父级 | 作者名（供自定义模板使用） |
| `analytics_baidu` | 否 | - | 可选百度统计 ID（不填则不注入统计脚本） |

#### 2. 图片节点（含 `url`）

| 字段 | 必填 | 默认值 | 说明 |
| :--- | :--- | :--- | :--- |
| `url` | 是 | - | 本地图片相对路径（如 `"a1.jpg"`、`"/image/a1.jpg"`）或 `http(s)://` 外链 |
| `title` | 否 | 文件名 | 图片标题，显示在卡片左下角及灯箱底部 |
| `description` | 否 | - | 图片描述，显示在灯箱字幕区域 |
| `exif` | 否 | 自动解析 | 手动声明 EXIF（`focal`、`iso`、`shutter`、`aperture`），会与本地自动解析结果合并并优先采用手动值 |
| `extra` | 否 | 继承相册 | 覆盖所属相册的 CDN EXIF 配置 |

---

## 图片路径与 EXIF 机制

### 1. 本地图片
- 将图片放置在 `image/` 目录下，配置中写成 `"a1.jpg"`、`"foo/c.jpg"` 或 `"/image/a1.jpg"` 均可自动识别。
- 构建时会读取 `focal`、`iso`、`shutter`、`aperture` 四个常用字段，并在卡片右下角统一格式化展示（如 `26mm`、`50`、`1/1339s`、`f/1.6`）。
- 若填写了本地路径但文件不存在，构建时会输出黄色警告提醒排查；若目录下存在 `.heic` / `.raw` / `.arw` 等浏览器不直出的格式，扫描时会跳过并提示转换。

### 2. CDN 图床图片（七牛云）
当图片托管在七牛云时，可在根或相册节点配置 `extra`（会自动向子相册与图片继承）：

```json
"extra": {
  "image_exif_query_suffix": "?exif",
  "image_style_suffix": "$blog"
}
```

前端会在页面加载后自动移除末尾的图片样式后缀 `image_style_suffix` 并请求 `image_exif_query_suffix` 补全 EXIF 展示；如果图片节点手动填写了 `exif`，则直接使用静态渲染结果，不再额外请求。

---

## 部署上线

构建完成后的 `public/` 目录即为纯静态网站，可直接上传至 Nginx、Cloudflare Pages、Vercel 或 GitHub Pages。

- **部署在域名根目录**（如 `https://photo.example.com/`）：`base_url` 留空即可。
- **部署在子路径**（如 `https://username.github.io/photo/`）：在根节点配置 `"base_url": "/photo"`，所有页面链接、面包屑、图片与静态资源会自动加上 `/photo` 前缀。

---

## 主题开发与二次开发

### 自定义主题

当前支持单模板引擎 [Tera](https://tera.netlify.app/docs/)。默认情况下 `blog-cli` 使用内置主题；如需自定义样式或 HTML，可先导出默认主题再修改（`blog-cli` 会优先读取当前目录下的 `template/`）：

```bash
blog-cli init --with-template
```

```text
template/
├── index.html      # 必需：所有相册页共用的主模板
├── favicon.ico     # 可选：站点图标
└── assets/         # 静态资源（CSS / JS / 字体等，会原样复制到 public/assets/）
```

模板常用变量：
- 根配置字段：`title`、`description`、`base_url`、`about`、`extra`、`breadcrumbs`（含 `title`、`path`、`current`）
- `children` 遍历项 `item`：
  - `item.category`：`"gallery"`（相册）或 `"photo"`（图片）
  - `item.title` / `item.description`
  - 相册专用：`item.path`（链接）、`item.cover`（封面原图）、`item.cover_thumb`（封面缩略图）
  - 图片专用：`item.url`（原图）、`item.thumb_url`（缩略图）、`item.parsed_info.exif`（含 `parsed`、`focal`、`iso`、`shutter`、`aperture`）

### 从源码构建与测试

```bash
# 运行单元测试
cargo test

# 编译 Release 可执行文件（产物位于 target/release/blog-cli）
cargo build --release
```

项目核心目录：
- `src/`：CLI 核心源码（`config.rs` 配置与目录扫描、`image.rs` EXIF 与缩略图、`parser.rs` 路径与树解析、`render.rs` 模板渲染、`command.rs` 资源复制、`server.rs` 预览服务）
- `template/`：默认前端主题（HTML5 UP Multiverse）
- `gui/`：早期的 Tauri 桌面端实验目录（当前暂不维护）
