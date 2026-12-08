//! GitHub Actions: 运行列表 / 详情 / 盯 / 重跑 / 取消 / 产物 / 工作流 / 手动触发喵~

use crate::console;
use std::io::Write;
use crate::gh;

const LIST_FIELDS: &str = "databaseId,displayTitle,workflowName,status,conclusion,headBranch,event,createdAt,url,headSha";
const VIEW_FIELDS: &str = "attempt,conclusion,createdAt,databaseId,displayTitle,event,headBranch,headSha,name,number,startedAt,status,updatedAt,url,workflowName,jobs";

fn state(status: &str, conclusion: &str) -> String {
    let table = [
        ("queued", "排队"), ("requested", "已请求"), ("waiting", "等待中"), ("pending", "待处理"),
        ("in_progress", "进行中"), ("completed", "已完成"), ("action_required", "需处理"),
        ("cancelled", "已取消"), ("stale", "已陈旧"), ("startup_failure", "启动失败"),
        ("success", "成功"), ("failure", "失败"), ("neutral", "中立"), ("skipped", "跳过"),
        ("timed_out", "超时"),
    ];
    let chosen = if !conclusion.is_empty() { conclusion } else { status };
    table.iter().find(|(k, _)| *k == chosen).map(|(_, v)| *v).unwrap_or(if chosen.is_empty() { "-" } else { chosen }).to_string()
}

fn workflow_state(value: &str) -> String {
    if value.starts_with("disabled") {
        return "已停用".into();
    }
    match value {
        "active" => "启用".into(),
        "deleted" => "已删除".into(),
        "unknown" => "未知".into(),
        other => other.into(),
    }
}

fn clock(value: &str) -> String {
    if value.len() >= 16 {
        format!("{} {}", &value[5..10], &value[11..16])
    } else if value.is_empty() {
        "-".into()
    } else {
        value.to_string()
    }
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn iso_epoch(value: &str) -> Option<f64> {
    if value.len() < 19 {
        return None;
    }
    let year: i64 = value.get(0..4)?.parse().ok()?;
    let month: i64 = value.get(5..7)?.parse().ok()?;
    let day: i64 = value.get(8..10)?.parse().ok()?;
    let hour: i64 = value.get(11..13)?.parse().ok()?;
    let minute: i64 = value.get(14..16)?.parse().ok()?;
    let second: i64 = value.get(17..19)?.parse().ok()?;
    Some((days_from_civil(year, month, day) * 86400 + hour * 3600 + minute * 60 + second) as f64)
}

fn elapsed(started: &str, ended: &str) -> String {
    let (Some(a), Some(b)) = (iso_epoch(started), iso_epoch(ended)) else { return "-".into() };
    let seconds = b - a;
    if seconds < 0.0 {
        return "-".into();
    }
    if seconds >= 3600.0 {
        format!("{:.1}h", seconds / 3600.0)
    } else if seconds >= 60.0 {
        format!("{}m{:02}s", (seconds / 60.0) as i64, (seconds % 60.0) as i64)
    } else {
        format!("{seconds:.0}s")
    }
}

fn filters(workflow: &str, branch: &str, status: &str, event: &str, user: &str) -> Vec<String> {
    let mut args = Vec::new();
    for (flag, value) in [("--workflow", workflow), ("--branch", branch), ("--status", status), ("--event", event), ("--user", user)] {
        if !value.is_empty() {
            args.push(flag.into());
            args.push(value.into());
        }
    }
    args
}

pub struct ListOpts<'a> {
    pub workflow: &'a str,
    pub branch: &'a str,
    pub status: &'a str,
    pub event: &'a str,
    pub user: &'a str,
    pub limit: i64,
    pub all: bool,
}

pub fn list_runs(target: &str, opts: &ListOpts) {
    let gh = gh::require("管理工作流", "");
    let mut args = vec!["run".to_string(), "list".into(), "-L".into(), opts.limit.max(1).to_string(), "--json".into(), LIST_FIELDS.into()];
    args.extend(filters(opts.workflow, opts.branch, opts.status, opts.event, opts.user));
    args.extend(gh::repo_args(target));
    if opts.all {
        args.push("--all".into());
    }
    let data = gh::json_out(&gh, &args, "列出运行");
    let items = data.as_array().cloned().unwrap_or_default();
    if items.is_empty() {
        console::info("没有匹配的运行\n提示: 工作流要跑过至少一次; 手动触发用 gitx actions dispatch <工作流>");
        return;
    }
    let mut table = console::Table::new(&["运行号", "状态", "工作流", "标题", "分支", "触发", "时间"])
        .title(&format!("最近 {} 次运行", items.len()));
    for run in &items {
        table.row(vec![
            (run.get("databaseId").and_then(|v| v.as_i64()).unwrap_or(0).to_string(), console::S::Num),
            (state(run.get("status").and_then(|v| v.as_str()).unwrap_or(""), run.get("conclusion").and_then(|v| v.as_str()).unwrap_or("")), console::S::Normal),
            (run.get("workflowName").and_then(|v| v.as_str()).unwrap_or("-").chars().take(24).collect(), console::S::Normal),
            (run.get("displayTitle").and_then(|v| v.as_str()).unwrap_or("").chars().take(44).collect(), console::S::Key),
            (run.get("headBranch").and_then(|v| v.as_str()).unwrap_or("-").chars().take(20).collect(), console::S::Dim),
            (run.get("event").and_then(|v| v.as_str()).unwrap_or("-").chars().take(20).collect(), console::S::Normal),
            (clock(run.get("createdAt").and_then(|v| v.as_str()).unwrap_or("")), console::S::Dim),
        ]);
    }
    table.print();
    console::info("看详情: gitx actions view <运行号>   |   看日志: gitx actions view <运行号> --log-failed");
}

pub struct ViewOpts<'a> {
    pub job: &'a str,
    pub attempt: i64,
    pub log: bool,
    pub log_failed: bool,
    pub verbose: bool,
    pub web: bool,
    pub exit_status: bool,
}

pub fn view(run_id: &str, target: &str, opts: &ViewOpts) {
    let gh = gh::require("管理工作流", "");
    let mut args = vec!["run".to_string(), "view".into()];
    if !run_id.is_empty() {
        args.push(run_id.into());
    }
    args.extend(gh::repo_args(target));
    if !opts.job.is_empty() {
        args.extend(["--job".into(), opts.job.into()]);
    }
    if opts.attempt > 0 {
        args.extend(["--attempt".into(), opts.attempt.to_string()]);
    }
    if opts.log || opts.log_failed || opts.web {
        if opts.log { args.push("--log".into()); }
        if opts.log_failed { args.push("--log-failed".into()); }
        if opts.web { args.push("--web".into()); }
        if opts.exit_status { args.push("--exit-status".into()); }
        if opts.web {
            gh::run(&gh, &args, "查看运行");
            return;
        }
        let (code, out, err) = gh::capture(&gh, &args);
        if !out.is_empty() {
            print!("{out}");
            let _ = std::io::stdout().flush();
        }
        if code != 0 {
            let reason = if err.is_empty() { "作业未启动或已取消".to_string() } else { err };
            console::warn(&format!("日志不完整: {reason}"));
        } else if opts.log_failed && out.trim().is_empty() {
            console::warn("没有失败日志 (运行可能已取消, 或所有作业都成功)");
        }
        return;
    }
    args.extend(["--json".into(), VIEW_FIELDS.into()]);
    let run = gh::json_out(&gh, &args, "查看运行");
    if !run.is_object() {
        console::error("运行数据异常, 请稍后重试");
    }
    let display = run.get("displayTitle").and_then(|v| v.as_str()).unwrap_or("");
    console::print(&format!("{} {}  {}", console::paint(&run.get("databaseId").and_then(|v| v.as_i64()).map(|n| n.to_string()).unwrap_or_else(|| run_id.into()), console::S::Key), display, console::paint(&format!("({})", state(run.get("status").and_then(|v| v.as_str()).unwrap_or(""), run.get("conclusion").and_then(|v| v.as_str()).unwrap_or(""))), console::S::Dim)));
    console::print(&format!("工作流: {}    分支: {}    事件: {}", run.get("workflowName").and_then(|v| v.as_str()).unwrap_or("-"), run.get("headBranch").and_then(|v| v.as_str()).unwrap_or("-"), run.get("event").and_then(|v| v.as_str()).unwrap_or("-")));
    let sha = run.get("headSha").and_then(|v| v.as_str()).unwrap_or("");
    console::print(&format!("提交: {}    耗时: {}    时间: {}", &sha[..sha.len().min(8)], elapsed(run.get("startedAt").and_then(|v| v.as_str()).unwrap_or(""), run.get("updatedAt").and_then(|v| v.as_str()).unwrap_or("")), clock(run.get("createdAt").and_then(|v| v.as_str()).unwrap_or(""))));
    if let Some(url) = run.get("url").and_then(|v| v.as_str()) {
        console::print(&console::paint(url, console::S::Dim));
    }
    let jobs = run.get("jobs").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    if jobs.is_empty() {
        console::info("该运行没有作业 (可能还在排队)");
    } else {
        let mut table = console::Table::new(&["作业", "状态", "耗时", "编号"]).title(&format!("作业 {} 个", jobs.len()));
        for job in &jobs {
            table.row(vec![
                (job.get("name").and_then(|v| v.as_str()).unwrap_or("-").chars().take(48).collect(), console::S::Normal),
                (state(job.get("status").and_then(|v| v.as_str()).unwrap_or(""), job.get("conclusion").and_then(|v| v.as_str()).unwrap_or("")), console::S::Normal),
                (elapsed(job.get("startedAt").and_then(|v| v.as_str()).unwrap_or(""), job.get("completedAt").and_then(|v| v.as_str()).unwrap_or("")), console::S::Dim),
                (job.get("databaseId").and_then(|v| v.as_i64()).unwrap_or(0).to_string(), console::S::Dim),
            ]);
        }
        table.print();
        if opts.verbose {
            let mut rows = Vec::new();
            for job in &jobs {
                let name = job.get("name").and_then(|v| v.as_str()).unwrap_or("-");
                if let Some(steps) = job.get("steps").and_then(|v| v.as_array()) {
                    for step in steps {
                        rows.push((name, step));
                    }
                }
            }
            if !rows.is_empty() {
                let mut table = console::Table::new(&["作业", "步骤", "状态", "耗时"]).title(&format!("步骤 {} 个", rows.len()));
                for (name, step) in rows {
                    table.row(vec![
                        (name.chars().take(24).collect(), console::S::Normal),
                        (format!("{} {}", step.get("number").and_then(|v| v.as_i64()).unwrap_or(0), step.get("name").and_then(|v| v.as_str()).unwrap_or("")).chars().take(48).collect::<String>(), console::S::Normal),
                        (state(step.get("status").and_then(|v| v.as_str()).unwrap_or(""), step.get("conclusion").and_then(|v| v.as_str()).unwrap_or("")), console::S::Normal),
                        (elapsed(step.get("startedAt").and_then(|v| v.as_str()).unwrap_or(""), step.get("completedAt").and_then(|v| v.as_str()).unwrap_or("")), console::S::Dim),
                    ]);
                }
                table.print();
            }
        }
    }
    console::info(&format!("日志: gitx actions view {} --log-failed   |   产物: gitx actions download {}", run.get("databaseId").and_then(|v| v.as_i64()).map(|n| n.to_string()).unwrap_or_else(|| run_id.into()), run.get("databaseId").and_then(|v| v.as_i64()).map(|n| n.to_string()).unwrap_or_else(|| run_id.into())));
    if opts.exit_status {
        let conclusion = run.get("conclusion").and_then(|v| v.as_str()).unwrap_or("");
        if !["success", "neutral", "skipped"].contains(&conclusion) {
            std::process::exit(1);
        }
    }
}

pub fn watch(run_id: &str, target: &str, interval: i64, compact: bool, exit_status: bool) {
    let gh = gh::require("管理工作流", "");
    let mut args = vec!["run".to_string(), "watch".into()];
    if !run_id.is_empty() { args.push(run_id.into()); }
    args.extend(gh::repo_args(target));
    if interval > 0 { args.extend(["--interval".into(), interval.to_string()]); }
    if compact { args.push("--compact".into()); }
    if exit_status { args.push("--exit-status".into()); }
    gh::run(&gh, &args, "盯运行");
}

pub fn rerun(run_id: &str, target: &str, failed: bool, job: &str, debug: bool) {
    let gh = gh::require("管理工作流", "");
    let mut args = vec!["run".to_string(), "rerun".into()];
    if !run_id.is_empty() { args.push(run_id.into()); }
    args.extend(gh::repo_args(target));
    if failed { args.push("--failed".into()); }
    if !job.is_empty() { args.extend(["--job".into(), job.into()]); }
    if debug { args.push("--debug".into()); }
    gh::run(&gh, &args, "重跑");
    console::done(&format!("重跑已提交   盯进度: gitx actions watch{}", if run_id.is_empty() { String::new() } else { format!(" {run_id}") }));
}

pub fn cancel(run_id: &str, target: &str, force: bool) {
    let gh = gh::require("管理工作流", "");
    let mut args = vec!["run".to_string(), "cancel".into()];
    if !run_id.is_empty() { args.push(run_id.into()); }
    args.extend(gh::repo_args(target));
    if force { args.push("--force".into()); }
    gh::run(&gh, &args, "取消运行");
    console::done("取消请求已发出");
}

pub fn download(run_id: &str, target: &str, dest: &str, names: &[String], patterns: &[String]) {
    let gh = gh::require("管理工作流", "");
    let mut args = vec!["run".to_string(), "download".into()];
    if !run_id.is_empty() { args.push(run_id.into()); }
    args.extend(["-D".into(), dest.into()]);
    args.extend(gh::repo_args(target));
    for name in names { args.extend(["--name".into(), name.clone()]); }
    for pattern in patterns { args.extend(["--pattern".into(), pattern.clone()]); }
    console::step(&format!("下载产物到 {dest} ..."));
    gh::run(&gh, &args, "下载产物");
    console::done(&format!("产物已下载到 {dest}"));
}

pub fn workflows(target: &str, limit: i64, all: bool) {
    let gh = gh::require("管理工作流", "");
    let mut args = vec!["workflow".to_string(), "list".into(), "-L".into(), limit.max(1).to_string(), "--json".into(), "id,name,path,state".into()];
    args.extend(gh::repo_args(target));
    if all { args.push("--all".into()); }
    let data = gh::json_out(&gh, &args, "列出工作流");
    let items = data.as_array().cloned().unwrap_or_default();
    if items.is_empty() {
        console::info("仓库里没有工作流\n提示: 工作流文件放在 .github/workflows/*.yml");
        return;
    }
    let mut table = console::Table::new(&["工作流", "状态", "路径", "编号"]).title(&format!("工作流 {} 个", items.len()));
    for flow in &items {
        table.row(vec![
            (flow.get("name").and_then(|v| v.as_str()).unwrap_or("-").chars().take(32).collect(), console::S::Key),
            (workflow_state(flow.get("state").and_then(|v| v.as_str()).unwrap_or("")), console::S::Normal),
            (flow.get("path").and_then(|v| v.as_str()).unwrap_or("").into(), console::S::Dim),
            (flow.get("id").and_then(|v| v.as_i64()).unwrap_or(0).to_string(), console::S::Normal),
        ]);
    }
    table.print();
    console::info("手动触发: gitx actions dispatch <工作流文件名或名称>   |   看运行: gitx actions");
}

pub fn dispatch(workflow: &str, target: &str, ref_: &str, fields: &[String], raw_fields: &[String], json_input: bool) {
    let gh = gh::require("管理工作流", "");
    let mut args = vec!["workflow".to_string(), "run".into(), workflow.into()];
    args.extend(gh::repo_args(target));
    if !ref_.is_empty() { args.extend(["--ref".into(), ref_.into()]); }
    for item in fields { args.extend(["-F".into(), item.clone()]); }
    for item in raw_fields { args.extend(["-f".into(), item.clone()]); }
    if json_input { args.push("--json".into()); }
    gh::run(&gh, &args, "触发工作流");
    console::done(&format!("已触发 {workflow}   看进度: gitx actions{}", if ref_.is_empty() { String::new() } else { format!(" --branch {ref_}") }));
}
