//! 终端输出: Catppuccin Mocha 紫系配色 + 普通表格 (纯 CLI, 无 TUI 库喵~)

use std::io::{self, IsTerminal, Write};
use std::sync::OnceLock;
use unicode_width::UnicodeWidthStr;

#[derive(Clone, Copy, PartialEq)]
pub enum S {
    Normal,
    Dim,
    Key,
    Num,
    Ok,
    Warn,
    Err,
}

fn ansi(style: S) -> &'static str {
    match style {
        S::Normal => "\x1b[0m",
        S::Dim => "\x1b[38;2;108;112;134m",
        S::Key => "\x1b[38;2;203;166;247m",
        S::Num => "\x1b[38;2;137;180;250m",
        S::Ok => "\x1b[38;2;166;227;161m",
        S::Warn => "\x1b[38;2;249;226;175m",
        S::Err => "\x1b[38;2;243;139;168m",
    }
}

static COLOR: OnceLock<bool> = OnceLock::new();

pub fn set_color(mode: &str) {
    let enabled = match mode {
        "never" => false,
        _ => {
            std::env::var_os("NO_COLOR").is_none()
                && (std::env::var("CLICOLOR_FORCE").map(|v| v != "0").unwrap_or(false)
                    || io::stdout().is_terminal())
        }
    };
    let _ = COLOR.set(enabled);
}

fn color_on() -> bool {
    *COLOR.get().unwrap_or(&false)
}

pub fn paint(text: &str, style: S) -> String {
    if !color_on() || style == S::Normal {
        return text.to_string();
    }
    format!("{}{}\x1b[0m", ansi(style), text)
}

pub fn print(text: &str) {
    println!("{text}");
}

pub fn info(text: &str) {
    println!("{} {}", paint("\u{f05a}", S::Key), text);
}

pub fn step(text: &str) {
    println!("{} {}", paint("\u{f061}", S::Key), text);
}

pub fn done(text: &str) {
    println!("{} {}", paint("\u{f00c}", S::Ok), text);
}

pub fn warn(text: &str) {
    eprintln!("{} {}", paint("\u{f071}", S::Warn), text);
}

pub fn error(text: &str) -> ! {
    eprintln!("{} {}", paint("\u{f00d}", S::Err), text);
    std::process::exit(1)
}

pub fn soft_error(text: &str) {
    eprintln!("{} {}", paint("\u{f00d}", S::Err), text);
}

pub fn hint(text: &str) {
    println!("{} {}", paint("\u{f0eb}", S::Dim), paint(text, S::Dim));
}

pub fn title(text: &str) {
    println!();
    println!("{} {}", paint("\u{f0da}", S::Key), paint(text, S::Key));
}

pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

fn width(text: &str) -> usize {
    UnicodeWidthStr::width(text)
}

fn pad(text: &str, size: usize) -> String {
    let w = width(text);
    if w >= size {
        text.to_string()
    } else {
        format!("{text}{}", " ".repeat(size - w))
    }
}

pub struct Table {
    headers: Vec<String>,
    rows: Vec<Vec<(String, S)>>,
    title: String,
}

impl Table {
    pub fn new(headers: &[&str]) -> Self {
        Self {
            headers: headers.iter().map(|s| s.to_string()).collect(),
            rows: Vec::new(),
            title: String::new(),
        }
    }

    pub fn title(mut self, title: &str) -> Self {
        self.title = title.to_string();
        self
    }

    pub fn row(&mut self, cells: Vec<(String, S)>) {
        self.rows.push(cells);
    }

    pub fn print(&self) {
        if !self.title.is_empty() {
            println!("{}", paint(&self.title, S::Key));
        }
        let cols = self.headers.len();
        let mut widths: Vec<usize> = self.headers.iter().map(|h| width(h)).collect();
        for row in &self.rows {
            for i in 0..cols {
                if let Some((text, _)) = row.get(i) {
                    widths[i] = widths[i].max(width(text));
                }
            }
        }
        let mut head = String::new();
        for i in 0..cols {
            if i > 0 {
                head.push_str("  ");
            }
            head.push_str(&pad(&self.headers[i], widths[i]));
        }
        println!("{}", paint(&head, S::Dim));
        for row in &self.rows {
            let mut line = String::new();
            for i in 0..cols {
                if i > 0 {
                    line.push_str("  ");
                }
                let (text, style) = row.get(i).cloned().unwrap_or_else(|| (String::new(), S::Normal));
                line.push_str(&paint(&pad(&text, widths[i]), style));
            }
            println!("{}", line.trim_end());
        }
    }
}

/// 终端编号选择: 纯 CLI (无方向键 / 无 TUI), 输入序号或关键词筛选.
pub fn select(prompt: &str, items: &[String]) -> Option<usize> {
    if items.is_empty() {
        return None;
    }
    if !io::stdin().is_terminal() {
        return Some(0);
    }
    for (i, item) in items.iter().enumerate() {
        println!("  {} {}", paint(&format!("{:>2}.", i + 1), S::Num), item);
    }
    loop {
        print!("{} [1-{} / 关键词 / 回车=1]: ", prompt, items.len());
        let _ = io::stdout().flush();
        let mut line = String::new();
        if io::stdin().read_line(&mut line).is_err() {
            return None;
        }
        let text = line.trim();
        if text.is_empty() {
            return Some(0);
        }
        if let Ok(n) = text.parse::<usize>() {
            if n >= 1 && n <= items.len() {
                return Some(n - 1);
            }
            continue;
        }
        let hits: Vec<usize> = items
            .iter()
            .enumerate()
            .filter(|(_, item)| item.to_lowercase().contains(&text.to_lowercase()))
            .map(|(i, _)| i)
            .collect();
        match hits.len() {
            0 => warn("没有匹配项, 重新输入"),
            1 => return Some(hits[0]),
            _ => {
                for i in &hits {
                    println!("  {} {}", paint(&format!("{:>2}.", i + 1), S::Num), items[*i]);
                }
            }
        }
    }
}

pub fn text(prompt: &str, default: &str) -> Option<String> {
    if default.is_empty() {
        print!("{prompt}: ");
    } else {
        print!("{prompt} [{default}]: ");
    }
    let _ = io::stdout().flush();
    let mut line = String::new();
    if io::stdin().read_line(&mut line).is_err() {
        return None;
    }
    let value = line.trim().to_string();
    Some(if value.is_empty() { default.to_string() } else { value })
}

pub fn ask(prompt: &str, default: bool) -> bool {
    if !io::stdin().is_terminal() {
        return default;
    }
    let suffix = if default { "[Y/n]" } else { "[y/N]" };
    print!("{prompt} {suffix} ");
    let _ = io::stdout().flush();
    let mut line = String::new();
    if io::stdin().read_line(&mut line).is_err() {
        return default;
    }
    match line.trim().to_lowercase().as_str() {
        "" => default,
        "y" | "yes" | "是" => true,
        _ => false,
    }
}


pub fn is_terminal() -> bool {
    io::stdin().is_terminal()
}

pub fn open_browser(url: &str) {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("cmd").args(["/C", "start", "", url]).status();
        return;
    }
    #[cfg(not(windows))]
    for opener in ["xdg-open", "open"] {
        if std::process::Command::new(opener)
            .arg(url)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
        {
            return;
        }
    }
    hint("未能自动打开浏览器, 请手动访问上面的链接");
}