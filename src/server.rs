use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Component, Path, PathBuf};
use std::time::Duration;
use urlencoding::decode;

fn content_type_for(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("html") | Some("htm") => "text/html; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("js") => "application/javascript; charset=utf-8",
        Some("json") => "application/json; charset=utf-8",
        Some("xml") => "application/xml; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("avif") => "image/avif",
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("gif") => "image/gif",
        Some("ico") => "image/x-icon",
        Some("woff2") => "font/woff2",
        Some("woff") => "font/woff",
        Some("ttf") => "font/ttf",
        Some("eot") => "application/vnd.ms-fontobject",
        _ => "application/octet-stream",
    }
}

pub fn resolve_request_path(root: &Path, url_path: &str) -> Option<PathBuf> {
    let clean_path = url_path.split(['?', '#']).next().unwrap_or("/");
    let decoded = decode(clean_path).ok()?;
    let rel = decoded.trim_start_matches('/');

    let mut target = root.to_path_buf();
    if !rel.is_empty() {
        for comp in Path::new(rel).components() {
            match comp {
                Component::Normal(part) => target.push(part),
                Component::CurDir => {}
                _ => return None,
            }
        }
    }

    if target.is_dir() {
        target.push("index.html");
    }

    if target.is_file() {
        Some(target)
    } else {
        None
    }
}

fn write_response(mut stream: TcpStream, status: &str, content_type: &str, body: &[u8]) {
    let header = format!(
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        status,
        content_type,
        body.len()
    );
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(body);
}

fn handle_client(stream: TcpStream, root: &Path) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let mut reader = BufReader::new(&stream);
    let mut request_line = String::new();
    if reader.read_line(&mut request_line).is_err() {
        return;
    }

    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let raw_path = parts.next().unwrap_or("/");

    if method != "GET" && method != "HEAD" {
        write_response(
            stream,
            "405 Method Not Allowed",
            "text/plain; charset=utf-8",
            b"Method Not Allowed",
        );
        return;
    }

    match resolve_request_path(root, raw_path) {
        Some(file_path) => match fs::read(&file_path) {
            Ok(bytes) => {
                let mime = content_type_for(&file_path);
                if method == "HEAD" {
                    write_response(stream, "200 OK", mime, &[]);
                } else {
                    write_response(stream, "200 OK", mime, &bytes);
                }
            }
            Err(_) => write_response(
                stream,
                "500 Internal Server Error",
                "text/plain; charset=utf-8",
                b"Failed to read file",
            ),
        },
        None => write_response(
            stream,
            "404 Not Found",
            "text/plain; charset=utf-8",
            b"404 Not Found",
        ),
    }
}

pub fn serve_dir(root: &Path, port: u16) -> Result<(), String> {
    if !root.is_dir() {
        return Err(format!("预览目录 {} 不存在，请先运行 build", root.display()));
    }
    let addr = format!("127.0.0.1:{}", port);
    let listener =
        TcpListener::bind(&addr).map_err(|e| format!("无法绑定地址 {}: {}", addr, e))?;

    println!("🚀 本地预览服务已启动: http://{}", addr);
    println!("   静态根目录: {}", root.display());

    for stream in listener.incoming().flatten() {
        let root_buf = root.to_path_buf();
        std::thread::spawn(move || handle_client(stream, &root_buf));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn test_resolve_request_path_decodes_unicode_and_blocks_traversal() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("blog_cli_srv_test_{}", nonce));
        let sub = root.join("中文 相册");
        fs::create_dir_all(&sub).unwrap();
        fs::write(root.join("index.html"), b"root").unwrap();
        fs::write(sub.join("index.html"), b"sub").unwrap();

        assert_eq!(
            resolve_request_path(&root, "/").unwrap(),
            root.join("index.html")
        );
        assert_eq!(
            resolve_request_path(&root, "/%E4%B8%AD%E6%96%87%20%E7%9B%B8%E5%86%8C/").unwrap(),
            sub.join("index.html")
        );
        assert!(resolve_request_path(&root, "/../etc/passwd").is_none());

        let _ = fs::remove_dir_all(&root);
    }
}
