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
- **双层极限图片压缩**：默认将本地静态照片编码为高画质 **AVIF**（缩略图 `800px` + 展示大图 `2048px`），可在肉眼几乎无损的情况下把 20MB 级相机直出压缩到百 KB 级别，大幅加快网页加载速度；也支持 `--image-format original` 保留原格式极限压缩
- **EXIF 方向矫正与拍摄参数**：本地照片自动读取焦距（`focal`）、`ISO`、快门（`shutter`）、光圈（`aperture`）并在压缩前按 EXIF Orientation 自动纠正竖拍旋转；也支持七牛云 CDN `?exif` 或手动覆盖
- **增量缓存，秒级重建**：压缩大图与缩略图均缓存于 `.blog-cache/`，未修改的图片跳过重复编码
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
| `blog-cli build` | 构建静态站点到 `public/` | `-c/--config <路径>`、`-o/--output <目录>`、`-i/--image-dir <目录>`、`-t/--template-dir <目录>`、`--image-format <avif\|original>`、`--image-quality <1-100>`、`--image-max-width <像素>`、`--no-thumbs`、`--no-compress` |
| `blog-cli serve` | 启动本地静态预览服务器 | `-d/--dir <目录>`（默认 `public`）、`-p/--port <端口>`（默认 `8080`）、`-b/--build`、`-o/--open`、`--image-format`、`--no-compress` |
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
| `about` | 否 | 继承父级 | 导航栏链接（桌面端右下角 / 移动端右上角），包含 `text` 与 `url`；省略或零配置时不展示 |
| `extra` | 否 | 继承父级 | CDN 图床 EXIF 接口配置（见下文） |
| `base_url` | 否 | `""` | 子路径部署前缀（仅根节点配置，例如 `"/photo"`） |
| `site_url` | 否 | - | 站点完整域名（例如 `"https://example.com"`），配置后自动生成 `public/sitemap.xml` |
| `thumb_width` | 否 | `800` | 网格缩略图最长边像素（可被子相册覆盖） |
| `thumb_quality` | 否 | AVIF `70` / JPEG `80` | 网格缩略图压缩质量（`1-100`，仅根节点生效） |
| `image_format` | 否 | `"avif"` | 压缩输出格式：`"avif"`（压缩率最高）或 `"original"`（保留 `.jpg`/`.png` 等原扩展名） |
| `image_max_width` | 否 | `2048` | 灯箱大图最长边像素上限（设为 `0` 则保留原始分辨率） |
| `image_quality` | 否 | AVIF `80` / JPEG `86` | 灯箱大图压缩质量（`1-100`） |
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

### “关于我”按钮展示说明

- **触发条件**：仅当配置中包含 `about`（含 `text` 和 `url`）时才会渲染；配置在根节点后会自动继承到所有子相册。
  - **零配置模式 / `blog-cli scan`**：默认不包含 `about` 字段，因此不会展示；运行 `blog-cli scan` 导出 `config.json` 后手动添加 `about` 并重新构建即可显示。
  - **`blog-cli init`**：会默认附带一个示例 `about` 配置。
- **位置与预览方式**：桌面端固定在页面底部栏**右下角**，移动端（≤ `736px`）会移动到顶部栏**右上角**。由于页面依赖 `/assets/...` 加载样式与脚本来滑入显示底部栏，**请使用 `blog-cli serve --build --open` 或 HTTP 服务器预览**，不要直接双击 `file://` 打开 `public/index.html`（否则底部栏与“关于我”不会显示）。

---

## 日常更新与维护（增删照片 / 配置文件）

### 1. 新增、替换或删除照片（`image/`）

根据你当前是否显式维护了 `children` 列表，操作方式有所区别：

- **零配置模式，或配置根节点省略了 `children`**（如 `blog-cli init` 生成的初始配置）：
  - 直接在 `image/` 中新增、替换或删除照片/子文件夹后，重新运行一次构建即可自动同步：
    ```bash
    blog-cli build
    # 或构建并预览
    blog-cli serve --build --open
    ```
- **配置文件中显式写了 `children` 列表**：
  - **新增照片**：将照片放入 `image/` 后，需在 `config.json` 对应位置补充该照片条目再执行 `blog-cli build`；若想直接用当前 `image/` 目录重建配置文件，可执行 `blog-cli scan --force`（**注意：会覆盖手写的 `title`、`description`、`about` 等自定义字段**）。
  - **删除照片**：从 `image/` 删除照片后，**必须同时删除 `config.json` 中的对应条目**，再运行 `blog-cli build`（否则构建会打印 `⚠️ 未找到本地图片` 警告，且页面该卡片会裂图）。
  - **提示**：如果你希望“保留全局配置（如 `title`、`about`、`base_url`），同时又让相册和照片始终自动跟随 `image/` 目录变化”，最省心的做法是**保留 `config.json` 里的全局字段，删除 `children` 字段**，并用各子目录的 `album.json` 补充相册信息。

### 2. 新增、修改或删除配置文件

- **新增或修改配置文件**：
  - 按 `config.json` → `config.yml` → `config.yaml` 优先级读取。无论是新建 `config.json`（如通过 `blog-cli init` / `blog-cli scan`），还是修改了 `about`、`slug`、`exif` 或子目录下的 `album.json`，只需重新运行 `blog-cli build` 即可生效。
- **删除配置文件**：
  - 删除根目录的 `config.json` / `config.yml` 后，下次运行 `blog-cli build` 会自动回退为**零配置模式**（扫描 `image/` 目录重新生成站点，原配置中的 `about`、`base_url`、外链图等自定义内容不再保留）；如需重新导出配置可运行 `blog-cli scan`。

### 3. 旧产物与缓存清理

- **旧页面自动清理**：每次执行 `blog-cli build` 都会先清空再重建 `public/`，已删除的照片、图片原图、缩略图和旧相册页面都会自动清除，不会残留。
- **缩略图缓存 `.blog-cache/`**：未修改的本地照片会直接复用 `.blog-cache/thumbs/` 中的缩略图缓存，替换同名文件也会自动识别重算；如需手动清理缓存或释放磁盘空间，直接删除 `.blog-cache/` 目录后重新 `blog-cli build` 即可。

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

构建完成后的 `public/` 目录即为纯静态网站，**不需要在服务器上安装 Rust 或运行 `blog-cli`**，将 `public/` 部署到任意静态托管或自有服务器即可。

### 1. 部署到自有服务器（VPS + `rsync` + Nginx / Caddy）

1. **本地构建并增量同步到服务器**：
   ```bash
   # 构建静态站点
   blog-cli build

   # 增量同步到服务器（--delete 会同步清理线上已删除的照片和旧页面）
   rsync -avz --delete ./public/ root@your-server-ip:/var/www/photo/
   ```
   > 后续每次更新照片或配置，只需重新执行以上两条命令（也可写进脚本一键发布）。

2. **服务器端配置**（任选 Nginx 或 Caddy）：
   - **Nginx 示例**（如 `/etc/nginx/conf.d/photo.conf`）：
     ```nginx
     server {
         listen 80;
         server_name photo.example.com;

         root /var/www/photo;
         index index.html;

         location / {
             try_files $uri $uri/ =404;
         }

         # 图片与静态资源开启长缓存
         location ~* \.(jpg|jpeg|png|webp|gif|ico|css|js|svg|woff2?)$ {
             expires 30d;
             add_header Cache-Control "public, immutable";
         }
     }
     ```
     配置完成后执行 `nginx -t && systemctl reload nginx`，建议使用 `certbot` 配置 HTTPS。
   - **Caddy 示例**（自动签发和续期 HTTPS）：
     ```caddyfile
     photo.example.com {
         root * /var/www/photo
         file_server
         encode zstd gzip
     }
     ```

### 2. 部署到静态托管平台 / 对象存储

可直接将 `public/` 上传或设置为发布目录（适用于 Cloudflare Pages、Vercel、GitHub Pages、阿里云 OSS / 腾讯云 COS 静态网站托管等）：

- **部署在域名根目录**（如 `https://photo.example.com/`）：`base_url` 留空即可。
- **部署在子路径**（如 `https://username.github.io/photo/`）：在根节点配置 `"base_url": "/photo"` 后重新 `blog-cli build`，所有页面链接、面包屑、图片与静态资源会自动加上 `/photo` 前缀。

### 3. 上线前检查

- 配置 `"site_url": "https://你的域名"` 可自动生成 `public/sitemap.xml`；
- 默认启用 **AVIF 双层压缩**（网格缩略图 `800px` + 灯箱大图 `2048px`），若需兼容极老旧浏览器可传 `--image-format original` 保留 JPEG/PNG 格式压缩；若需提供未压缩原图下载可加 `--no-compress`；
- 若线上开启 HTTPS，外链图片（如七牛云）地址也请使用 `https://`，避免浏览器混合内容拦截。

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
