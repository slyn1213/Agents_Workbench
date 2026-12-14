use super::{Workbench, latest_group_log};
use anyhow::{Context, Result, bail};
use std::fs;
use std::path::{Path, PathBuf};

const INVENTORY: &str = "intake/codex-inventory-v0.1.json";
const DESIGN: &str = "Agents_Workbench-frontend-v0.1.md";

fn group_log(folder: &Path) -> Result<PathBuf> {
    let log = latest_group_log(&folder.join("0000-01.jsonl"))?;
    if !log.is_file() {
        bail!("本项目群目录里没有月份记录文件");
    }
    Ok(log)
}

impl Workbench {
    pub fn desktop(dir: &Path) -> Result<Self> {
        let mut result = Self::new(dir)?;
        // An existing source registration, including a partial one, remains authoritative.
        if !result.config_path.exists() {
            if let Some(home) = dirs::home_dir() {
                let codex = home.join(".codex");
                let ag = home.join(".gemini/antigravity");
                result.defaults.codex_root =
                    codex.join("state_5.sqlite").is_file().then_some(codex);
                result.defaults.antigravity_root =
                    ag.join("conversation_summaries.db").is_file().then_some(ag);
            }
        }
        Ok(result)
    }

    pub fn register_directory(&self, kind: &str, path: &Path) -> Result<()> {
        let _guard = self.db()?;
        let mut cfg = self.config()?;
        if !path.is_absolute() || !path.is_dir() {
            bail!("请选择本机已有的目录");
        }
        match kind {
            "project" => {
                let file = path.join(INVENTORY);
                let inventory: serde_json::Value = serde_json::from_slice(
                    &fs::read(&file).context("此目录缺少 intake 下的项目盘点文件")?,
                )
                .context("项目盘点文件格式有误")?;
                if inventory["access"] != "local_only" || !inventory["threads"].is_array() {
                    bail!("请选择含本机项目盘点文件的工作台目录");
                }
                cfg.intake = Some(file);
                cfg.design = Some(path.join(DESIGN)).filter(|p| p.is_file());
            }
            "Codex" if path.join("state_5.sqlite").is_file() => {
                cfg.codex_root = Some(path.to_owned())
            }
            "Antigravity" if path.join("conversation_summaries.db").is_file() => {
                cfg.antigravity_root = Some(path.to_owned());
            }
            "WorkBuddy" if path.join("workbuddy.db").is_file() => {
                cfg.buddy_root = Some(path.to_path_buf())
            }
            "DeepSeek Harness" if path.join("storages/workspace.json").is_file() => {
                cfg.harness_root = Some(path.to_path_buf())
            }
            "WorkBuddy" => bail!("请选择含 workbuddy.db 的目录"),
            "DeepSeek Harness" => bail!("请选择含 storages/workspace.json 的目录"),
            "ClawChat" => cfg.group_log = Some(group_log(path)?),
            "Codex" => bail!("此目录缺少 state_5.sqlite"),
            "Antigravity" => bail!("此目录缺少 conversation_summaries.db"),
            _ => bail!("未知来源"),
        }
        let mut tmp =
            tempfile::NamedTempFile::new_in(self.config_path.parent().context("缺少配置目录")?)?;
        serde_json::to_writer_pretty(tmp.as_file_mut(), &cfg)?;
        tmp.as_file().sync_all()?;
        tmp.persist(&self.config_path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_registration_validates_and_preserves_other_sources_on_restart() {
        let dir = tempfile::tempdir().unwrap();
        let store = Workbench::new(dir.path()).unwrap();
        let project = dir.path().join("project");
        fs::create_dir_all(project.join("intake")).unwrap();
        fs::write(
            project.join(INVENTORY),
            r#"{"access":"local_only","threads":[]}"#,
        )
        .unwrap();
        fs::write(project.join(DESIGN), "preview").unwrap();
        store.register_directory("project", &project).unwrap();
        let saved = fs::read(&store.config_path).unwrap();
        assert!(store.register_directory("ClawChat", &project).is_err());
        assert!(store.register_directory("Codex", &project).is_err());
        assert_eq!(saved, fs::read(&store.config_path).unwrap());
        let id = format!("cnv_{}", "a".repeat(26));
        let group = dir.path().join("conversations").join(&id);
        fs::create_dir_all(&group).unwrap();
        fs::create_dir(dir.path().join("groups")).unwrap();
        fs::write(
            dir.path().join("groups").join(format!("{id}.md")),
            "# Example",
        )
        .unwrap();
        fs::write(group.join("2026-12.jsonl"), "").unwrap();
        store.register_directory("ClawChat", &group).unwrap();
        drop(store);
        let cfg = Workbench::new(dir.path()).unwrap().config().unwrap();
        assert_eq!(cfg.group_log, Some(group.join("2026-12.jsonl")));
        assert_eq!(cfg.intake, Some(project.join(INVENTORY)));
        assert_eq!(cfg.design, Some(project.join(DESIGN)));
    }
}
