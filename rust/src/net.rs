//! HTTP: GitHub API (带 token / 缓存) 与断点续传下载喵~

use crate::cache;
use crate::config;
use crate::console;
use anyhow::{anyhow, bail, Result};
use serde_json::Value;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

pub fn user_agent() -> String {
    format!("gitx/{}", env!("CARGO_PKG_VERSION"))
}

static TOKEN: LazyLock<String> = LazyLock::new(|| {
    let cfg = config::load();
    if !cfg.token.is_empty() {
        return cfg.token;
    }
    let output = std::process::Command::new("gh").args(["auth", "token"]).output();
    match output {
        Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout).trim().to_string(),
        _ => String::new(),
    }
});

pub fn api_token() -> String {
    TOKEN.clone()
}

fn request(url: &str, prefix: Option<&str>, headers: &[(&str, &str)]) -> Result<ureq::http::Response<ureq::Body>> {
    let wrapped = config::wrap(url, prefix);
    let mut req = ureq::get(&wrapped).header("User-Agent", &user_agent());
    for (key, value) in headers {
        req = req.header(*key, *value);
    }
    req.call().map_err(|e| anyhow!("{e}"))
}

pub fn api_get(url: &str, prefix: Option<&str>, quiet: bool) -> Option<Value> {
    let chain = config::proxy_chain(prefix);
    let last = chain.len().saturating_sub(1);
    for (index, candidate) in chain.iter().enumerate() {
        if let Some(value) = api_get_once(url, candidate.as_deref(), quiet && index == last) {
            return Some(value);
        }
    }
    None
}

fn api_get_once(url: &str, prefix: Option<&str>, quiet: bool) -> Option<Value> {
    let ttl = config::load().cache_ttl;
    let key = format!("api:{url}");
    if ttl != 0 {
        if let Some(hit) = cache::get(&key, None) {
            return Some(hit);
        }
    }
    let token = api_token();
    let mut req = ureq::get(&config::wrap(url, prefix))
        .header("User-Agent", &user_agent())
        .header("Accept", "application/vnd.github+json");
    if !token.is_empty() {
        req = req.header("Authorization", &format!("Bearer {token}"));
    }
    match req.call() {
        Ok(mut resp) => {
            let text = resp.body_mut().read_to_string().ok()?;
            let data: Value = serde_json::from_str(&text).ok()?;
            if ttl != 0 {
                cache::put(&key, &data);
            }
            Some(data)
        }
        Err(ureq::Error::StatusCode(code)) => {
            if !quiet {
                match code {
                    404 => console::soft_error("未找到该资源\n提示: 检查 owner/repo 是否正确, 或用 --tags 查看可用标签"),
                    403 | 429 => console::soft_error(&format!(
                        "GitHub API 受限 HTTP {code}: 匿名请求每小时 60 次\n提示: 设置 token 可提高到 5000 次/小时 (gitx config set token <token>)"
                    )),
                    _ => console::soft_error(&format!("API 请求失败 HTTP {code}: {url}")),
                }
            }
            None
        }
        Err(err) => {
            if !quiet {
                console::soft_error(&format!("API 请求失败: {err}\n提示: gitx proxy test 检查加速源, 或 --no-proxy 直连"));
            }
            None
        }
    }
}

pub fn api(url: &str, prefix: Option<&str>) -> Value {
    match api_get(url, prefix, false) {
        Some(value) => value,
        None => console::error("API 请求失败"),
    }
}

pub fn api_try(url: &str, prefix: Option<&str>) -> Option<Value> {
    api_get(url, prefix, true)
}

pub fn api_count(url: &str, prefix: Option<&str>) -> i64 {
    let token = api_token();
    let sep = if url.contains('?') { '&' } else { '?' };
    let full = format!("{url}{sep}per_page=1");
    let mut req = ureq::get(&config::wrap(&full, prefix))
        .header("User-Agent", &user_agent())
        .header("Accept", "application/vnd.github+json");
    if !token.is_empty() {
        req = req.header("Authorization", &format!("Bearer {token}"));
    }
    let Ok(resp) = req.call() else { return -1 };
    let link = resp
        .headers()
        .get("link")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let mut resp = resp;
    let text = resp.body_mut().read_to_string().unwrap_or_default();
    let Ok(data) = serde_json::from_str::<Value>(&text) else { return -1 };
    if let Some(page) = link.split("page=").nth(1).and_then(|rest| rest.split('>').next()) {
        if let Ok(n) = page.parse::<i64>() {
            return n;
        }
    }
    data.as_array().map(|a| a.len() as i64).unwrap_or(-1)
}

pub fn get_text(url: &str, prefix: Option<&str>) -> Result<String> {
    let mut resp = request(url, prefix, &[])?;
    resp.body_mut().read_to_string().map_err(|e| anyhow!("{e}"))
}

fn part_size(path: &Path) -> u64 {
    fs::metadata(path).map(|m| m.len()).unwrap_or(0)
}

/// 下载到 dest, 先写 .part, 完成后改名; 支持断点续传.
pub fn fetch(
    url: &str,
    dest: &str,
    prefix: Option<&str>,
    headers: &[(&str, &str)],
    size: u64,
    resume: bool,
) -> Result<u64> {
    let dest_path = Path::new(dest);
    if let Some(parent) = dest_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let part = PathBuf::from(format!("{dest}.part"));
    let mut start = if resume { part_size(&part) } else { 0 };
    if size > 0 && start >= size {
        let _ = fs::remove_file(&part);
        start = 0;
    }
    let wrapped = config::wrap(url, prefix);
    let mut req = ureq::get(&wrapped).header("User-Agent", &user_agent());
    for (key, value) in headers {
        req = req.header(*key, *value);
    }
    if start > 0 {
        req = req.header("Range", &format!("bytes={start}-"));
    }
    let mut resp = match req.call() {
        Ok(resp) => resp,
        Err(ureq::Error::StatusCode(416)) => {
            let _ = fs::remove_file(&part);
            return fetch(url, dest, prefix, headers, size, false);
        }
        Err(ureq::Error::StatusCode(code)) => bail!("下载失败 HTTP {code}: {url}"),
        Err(err) => bail!("下载失败: {err}\n提示: gitx proxy test 检查加速源, 或 gitx proxy on 开启加速"),
    };
    let status = resp.status().as_u16();
    let append = start > 0 && status == 206;
    let mut file = if append {
        OpenOptions::new().append(true).open(&part)?
    } else {
        if start > 0 {
            start = 0;
        }
        File::create(&part)?
    };
    let mut reader = resp.body_mut().as_reader();
    let written = io::copy(&mut reader, &mut file)?;
    file.flush()?;
    drop(file);
    let got = part_size(&part);
    if size > 0 && got != size {
        if start > 0 {
            console::warn(&format!(
                "续传结果不完整 ({} / {}), 已丢弃残留并重新下载",
                console::human_size(got),
                console::human_size(size)
            ));
            let _ = fs::remove_file(&part);
            return fetch(url, dest, prefix, headers, size, false);
        }
        bail!(
            "下载不完整: {} / {}\n提示: 网络中断, 重跑本命令会从 .part 续传 ({})",
            console::human_size(got),
            console::human_size(size),
            part.display()
        );
    }
    let _ = fs::rename(&part, dest_path);
    Ok(written)
}

pub fn fetch_to(url: &str, dest: &str, prefix: Option<&str>, size: u64, resume: bool) -> Result<u64> {
    let chain = config::proxy_chain(prefix);
    let mut last_err = None;
    for (index, candidate) in chain.iter().enumerate() {
        // 同一加速源再试一次, 镜像偶发 TLS/EOF 很常见
        for attempt in 0..2 {
            match fetch(url, dest, candidate.as_deref(), &[], size, resume) {
                Ok(written) => return Ok(written),
                Err(err) => {
                    last_err = Some(err);
                    if attempt == 0 {
                        std::thread::sleep(std::time::Duration::from_secs(1));
                    }
                }
            }
        }
        if index + 1 < chain.len() {
            console::warn("加速源下载失败, 换下一个节点重试...");
        }
    }
    Err(last_err.unwrap_or_else(|| anyhow!("下载失败")))
}

pub fn urlencode(text: &str) -> String {
    let mut out = String::new();
    for byte in text.as_bytes() {
        let c = *byte as char;
        if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '~') {
            out.push(c);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}
