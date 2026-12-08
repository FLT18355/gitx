//! 可再生的键值缓存 (~/.cache/gitx/entries) 喵~

use crate::config;
use crate::console;
use serde_json::Value;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

pub fn usable() -> bool {
    config::load().cache
}

pub fn ttl() -> i64 {
    config::load().cache_ttl.max(0)
}

fn entry_path(key: &str) -> PathBuf {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    key.hash(&mut hasher);
    config::cache_dir().join("entries").join(format!("{:016x}.json", hasher.finish()))
}

pub fn get(key: &str, ttl_seconds: Option<i64>) -> Option<Value> {
    if !usable() {
        return None;
    }
    let life = ttl_seconds.unwrap_or_else(ttl);
    if life <= 0 {
        return None;
    }
    let text = fs::read_to_string(entry_path(key)).ok()?;
    let raw: Value = serde_json::from_str(&text).ok()?;
    if raw.get("key")?.as_str()? != key {
        return None;
    }
    let at = raw.get("at")?.as_f64()?;
    if now() - at > life as f64 {
        return None;
    }
    raw.get("value").cloned()
}

pub fn put(key: &str, value: &Value) {
    if !usable() {
        return;
    }
    let life = ttl();
    if life <= 0 {
        return;
    }
    let path = entry_path(key);
    let payload = serde_json::json!({"key": key, "at": now(), "ttl": life, "value": value});
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(path, payload.to_string());
}

pub fn drop_key(key: &str) {
    let _ = fs::remove_file(entry_path(key));
}

pub fn entries() -> Vec<(String, f64, i64, u64)> {
    let root = config::cache_dir().join("entries");
    let mut out = Vec::new();
    let Ok(read) = fs::read_dir(&root) else { return out };
    for item in read.flatten() {
        let path = item.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let Ok(text) = fs::read_to_string(&path) else { continue };
        let Ok(raw) = serde_json::from_str::<Value>(&text) else { continue };
        let key = raw.get("key").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let at = raw.get("at").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let ttl = raw.get("ttl").and_then(|v| v.as_i64()).unwrap_or(0);
        let size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        out.push((key, at, ttl, size));
    }
    out.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    out
}

pub fn purge(expired_only: bool) -> usize {
    let mut count = 0;
    let current = now();
    for (key, at, ttl, _) in entries() {
        if expired_only && current - at <= ttl as f64 {
            continue;
        }
        drop_key(&key);
        count += 1;
    }
    count
}

pub fn flush() -> usize {
    purge(false)
}

pub fn files() -> Vec<(String, u64)> {
    let root = config::cache_dir();
    let mut out = Vec::new();
    fn walk(dir: &std::path::Path, base: &std::path::Path, out: &mut Vec<(String, u64)>) {
        let Ok(read) = fs::read_dir(dir) else { return };
        for item in read.flatten() {
            let path = item.path();
            if path.is_dir() {
                walk(&path, base, out);
            } else if let Ok(meta) = path.metadata() {
                let rel = path.strip_prefix(base).unwrap_or(&path).to_string_lossy().into_owned();
                out.push((rel, meta.len()));
            }
        }
    }
    walk(&root, &root, &mut out);
    out
}

pub fn info() {
    let root = config::cache_dir();
    console::info(&format!("缓存目录: {}", root.display()));
    let files = files();
    let kept = entries();
    if files.is_empty() {
        console::info("缓存是空的 (用到时自动生成)");
        return;
    }
    let mut table = console::Table::new(&["文件", "大小", "说明"]).title("缓存内容");
    let mut total = 0u64;
    for (name, size) in &files {
        if name.starts_with("entries/") {
            continue;
        }
        total += size;
        table.row(vec![
            (name.clone(), console::S::Normal),
            (console::human_size(*size), console::S::Normal),
            ("可再生数据, 删除后自动重建".into(), console::S::Dim),
        ]);
    }
    if !kept.is_empty() {
        let size: u64 = kept.iter().map(|e| e.3).sum();
        let alive = kept.iter().filter(|e| now() - e.1 <= e.2 as f64).count();
        total += size;
        table.row(vec![
            (format!("entries/ ({} 条)", kept.len()), console::S::Normal),
            (console::human_size(size), console::S::Normal),
            (format!("接口结果短期缓存, 未过期 {} 条 (默认 {} 秒)", alive, ttl()), console::S::Dim),
        ]);
    }
    table.print();
    console::info(&format!(
        "合计 {}   |   明细: gitx cache list   |   清理: gitx cache clear",
        console::human_size(total)
    ));
}

pub fn list_entries(all: bool) {
    let kept = entries();
    if kept.is_empty() {
        console::info("还没有键值缓存 (用过 gitx stat / search / release 之后就会有)");
        return;
    }
    let mut table = console::Table::new(&["缓存键", "写入", "有效期", "状态"])
        .title(&format!("缓存明细 ({} 条)", kept.len()));
    let current = now();
    for (key, at, ttl, _) in &kept {
        let alive = current - at <= *ttl as f64;
        if !all && !alive {
            continue;
        }
        table.row(vec![
            (key.chars().take(96).collect(), console::S::Normal),
            (time_text(*at), console::S::Normal),
            (format!("{ttl} 秒"), console::S::Normal),
            (if alive { "有效" } else { "已过期" }.into(), if alive { console::S::Ok } else { console::S::Dim }),
        ]);
    }
    table.print();
    if !all {
        console::hint("已过期的没列出来 (加 --all 看全部; 清理: gitx cache prune)");
    }
}

pub fn time_text(timestamp: f64) -> String {
    let secs = timestamp as i64;
    let output = std::process::Command::new("date")
        .args(["-d", &format!("@{secs}"), "+%m-%d %H:%M"])
        .output();
    match output {
        Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout).trim().to_string(),
        _ => "-".into(),
    }
}

pub fn prune() {
    let gone = purge(true);
    if gone == 0 {
        console::info("没有过期的缓存");
    } else {
        console::done(&format!("清掉 {gone} 条过期缓存"));
    }
}

pub fn clear(yes: bool) {
    let root = config::cache_dir();
    if !root.exists() {
        console::info("缓存已经是空的, 无需清理");
        return;
    }
    let total: u64 = files().iter().map(|f| f.1).sum();
    if !yes && !console::ask(&format!("删除缓存目录 {} (共 {})?", root.display(), console::human_size(total)), false) {
        console::error("已取消");
    }
    let _ = fs::remove_dir_all(&root);
    console::done(&format!("缓存已清理 (释放 {}, 下次使用自动重建)", console::human_size(total)));
}