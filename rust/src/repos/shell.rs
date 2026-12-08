//! 仓库编辑界面 (纯 CLI 编号菜单, 无 TUI 库) 喵~

use super::{
    archive, clone, delete, edit, fetch_repo, pick_repo, show_settings, star, EditOpts, Filters,
};
use crate::console;
use serde_json::Value;

fn topics(repo: &Value) -> Vec<String> {
    repo.get("repositoryTopics")
        .and_then(|v| v.as_array())
        .map(|items| items.iter().filter_map(|t| t.get("name").and_then(|v| v.as_str()).map(str::to_string)).collect())
        .unwrap_or_default()
}

fn ask_text(prompt: &str, current: &str) -> Option<String> {
    console::text(prompt, current)
}

fn edit_form(nwo: &str, repo: &Value) {
    loop {
        console::print("");
        console::print(&console::paint(&format!("== {nwo} =="), console::S::Key));
        show_settings(repo);
        let items = [
            "改描述",
            "改主页",
            "改话题",
            "改可见性",
            "改默认分支",
            "切换功能开关 (议题 / Wiki / 项目 / 讨论)",
            "模板仓库开关",
            "归档 / 取消归档",
            "收藏 / 取消收藏",
            "克隆到本地",
            "删除仓库",
            "完成",
        ];
        let labels: Vec<String> = items.iter().map(|s| s.to_string()).collect();
        let Some(choice) = console::select("选择操作", &labels) else { return };
        match choice {
            0 => {
                let current = repo.get("description").and_then(|v| v.as_str()).unwrap_or("");
                if let Some(value) = ask_text("新描述 (留空清空)", current) {
                    let mut opts = EditOpts { description: Some(&value), homepage: None, add_topics: &[], remove_topics: &[], visibility: "", default_branch: "", template: None, features: &[] };
                    let _ = &mut opts;
                    edit(nwo, &opts);
                    return;
                }
            }
            1 => {
                let current = repo.get("homepageUrl").and_then(|v| v.as_str()).unwrap_or("");
                if let Some(value) = ask_text("新主页 (留空清空)", current) {
                    let opts = EditOpts { description: None, homepage: Some(&value), add_topics: &[], remove_topics: &[], visibility: "", default_branch: "", template: None, features: &[] };
                    edit(nwo, &opts);
                    return;
                }
            }
            2 => {
                let current = topics(repo).join(",");
                if let Some(value) = ask_text("话题 (逗号分隔, 留空清空)", &current) {
                    let wanted: Vec<String> = value.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
                    let existing = topics(repo);
                    let add: Vec<String> = wanted.iter().filter(|t| !existing.contains(t)).cloned().collect();
                    let remove: Vec<String> = existing.iter().filter(|t| !wanted.contains(t)).cloned().collect();
                    let opts = EditOpts { description: None, homepage: None, add_topics: &add, remove_topics: &remove, visibility: "", default_branch: "", template: None, features: &[] };
                    edit(nwo, &opts);
                    return;
                }
            }
            3 => {
                let current = repo.get("visibility").and_then(|v| v.as_str()).unwrap_or("public");
                let choices = vec!["public".to_string(), "private".to_string(), "internal".to_string()];
                let Some(index) = console::select(&format!("当前 {current}, 选择新可见性"), &choices) else { continue };
                let visibility = choices[index].clone();
                if visibility == current {
                    console::info("可见性没有变化");
                    continue;
                }
                console::warn("改可见性有副作用: 会掉 star / 断掉复刻关系 / 关闭推送规则集");
                if !console::ask(&format!("确认把 {nwo} 改成 {visibility}?"), false) {
                    console::warn("已取消");
                    continue;
                }
                let opts = EditOpts { description: None, homepage: None, add_topics: &[], remove_topics: &[], visibility: &visibility, default_branch: "", template: None, features: &[] };
                edit(nwo, &opts);
                return;
            }
            4 => {
                let current = repo.get("defaultBranchRef").and_then(|v| v.get("name")).and_then(|v| v.as_str()).unwrap_or("main");
                if let Some(value) = ask_text("新默认分支", current) {
                    if value != current {
                        let opts = EditOpts { description: None, homepage: None, add_topics: &[], remove_topics: &[], visibility: "", default_branch: &value, template: None, features: &[] };
                        edit(nwo, &opts);
                        return;
                    }
                }
            }
            5 => {
                let mut features: Vec<(String, bool)> = Vec::new();
                for (field, zh) in [("hasIssuesEnabled", "议题 Issue"), ("hasWikiEnabled", "Wiki"), ("hasProjectsEnabled", "项目 Projects"), ("hasDiscussionsEnabled", "讨论 Discussions")] {
                    let current = repo.get(field).and_then(|v| v.as_bool()).unwrap_or(false);
                    features.push((field.to_string(), !current));
                    let _ = zh;
                }
                let labels: Vec<String> = features.iter().map(|(field, _)| format!("切换 {field}")).collect();
                let Some(index) = console::select("切换哪个功能?", &labels) else { continue };
                let (field, value) = features[index].clone();
                let opts = EditOpts { description: None, homepage: None, add_topics: &[], remove_topics: &[], visibility: "", default_branch: "", template: None, features: &[(field, value)] };
                edit(nwo, &opts);
                return;
            }
            6 => {
                let current = repo.get("isTemplate").and_then(|v| v.as_bool()).unwrap_or(false);
                let opts = EditOpts { description: None, homepage: None, add_topics: &[], remove_topics: &[], visibility: "", default_branch: "", template: Some(!current), features: &[] };
                edit(nwo, &opts);
                return;
            }
            7 => {
                let current = repo.get("isArchived").and_then(|v| v.as_bool()).unwrap_or(false);
                archive(nwo, !current);
                return;
            }
            8 => {
                let current = repo.get("viewerHasStarred").and_then(|v| v.as_bool()).unwrap_or(false);
                star(nwo, !current);
                return;
            }
            9 => {
                clone(nwo, "", 0);
                return;
            }
            10 => {
                delete(nwo, false);
                return;
            }
            _ => return,
        }
    }
}

pub fn shell(filters: &Filters) {
    let nwo = pick_repo(filters, "挑一个仓库");
    let repo = fetch_repo(&nwo);
    edit_form(&nwo, &repo);
}

pub fn edit_target(nwo: &str) {
    let repo = fetch_repo(nwo);
    edit_form(nwo, &repo);
}