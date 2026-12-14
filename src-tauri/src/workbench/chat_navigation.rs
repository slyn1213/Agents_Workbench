//! Open destinations already registered for the current project; never accept a URL or executable from the page.
use super::{Workbench, client_entry, client_program, enabled, is_registered_group_dir};
use anyhow::{Context, Result, bail};
use std::path::Path;
use std::process::Command;
use std::sync::Mutex;

static NAVIGATION: Mutex<()> = Mutex::new(());

impl Workbench {
    pub fn open_project_chat(&self, target: &str) -> Result<String> {
        let _navigation = NAVIGATION
            .try_lock()
            .map_err(|_| anyhow::anyhow!("正在切换会话，请稍候"))?;
        if !enabled(&*self.db()?, "ClawChat")? {
            bail!("ClawChat 来源已关闭");
        }
        let cfg = self.config()?;
        let folder = cfg
            .group_log
            .as_deref()
            .and_then(Path::parent)
            .context("尚未登记项目群")?;
        if !is_registered_group_dir(folder) || !folder.is_dir() {
            bail!("请先重新登记本项目群");
        }
        let exe = client_program(&client_entry("wm:group", "ClawChat", ""))
            .context("找不到已安装的 ClawChat 客户端")?;
        if target != "group" {
            bail!("未登记此会话");
        }
        let root = folder
            .parent()
            .and_then(Path::parent)
            .context("未登记群目录")?
            .canonicalize()?;
        let id = folder
            .file_name()
            .and_then(|name| name.to_str())
            .context("群目录无效")?;
        let marker = std::fs::read_to_string(root.join("groups").join(format!("{id}.md")))?;
        if let Some(name) = marker
            .lines()
            .next()
            .and_then(|line| line.strip_prefix("# "))
            .map(str::trim)
            .filter(|x| {
                !x.is_empty()
                    && x.chars().count() <= 48
                    && x.chars().all(|c| c.is_alphanumeric() || "-_·".contains(c))
            })
        {
            return activate_chat(name);
        }
        Command::new(exe)
            .spawn()
            .context("Windows 未能启动 ClawChat")?;
        Ok("已请求打开 ClawChat，请选择已登记的项目群".into())
    }
}
#[cfg(windows)]
fn activate_chat(group: &str) -> Result<String> {
    let result = run_helper(
        include_str!("open-group.ps1"),
        &[("AW_GROUP_NAME", std::ffi::OsStr::new(group))],
        22,
    )?;
    match result.as_str() {
        "OPEN" => Ok("已在 ClawChat 打开已登记的项目群".into()),
        "BACKGROUND" => Ok("ClawChat 已选中项目群，点击任务栏里的 ClawChat 即可查看".into()),
        "MULTIPLE" => bail!("发现同名会话，请在 ClawChat 内选择项目群"),
        "LANG" => bail!("Windows 缺少中文文字识别，请在 ClawChat 搜索项目群名称"),
        "FOCUS" => bail!("请点亮 ClawChat 窗口后重试"),
        "SEARCH" => bail!("未找到已登记的项目群，请在 ClawChat 打开聊天列表并核对群名"),
        "TITLE" => bail!("已选择会话，未能核对窗口标题，请在 ClawChat 确认群名"),
        _ => bail!("未能读取 ClawChat 的聊天列表，请确认客户端已登录"),
    }
}

#[cfg(not(windows))]
fn activate_chat(_group: &str) -> Result<String> {
    bail!("此入口需要 Windows 客户端")
}

#[cfg(windows)]
fn run_helper(script: &str, env: &[(&str, &std::ffi::OsStr)], timeout: u64) -> Result<String> {
    use std::os::windows::process::CommandExt;
    use std::process::Stdio;
    use std::time::{Duration, Instant};
    let system = std::env::var_os("SystemRoot").context("系统目录不可用")?;
    let shell = Path::new(&system).join("System32/WindowsPowerShell/v1.0/powershell.exe");
    let mut cmd = Command::new(shell);
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-Command",
        script.trim_start_matches('\u{feff}'),
    ])
    .envs(env.iter().copied());
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(0x08000000)
        .spawn()
        .context("Windows 无法启动会话定位")?;
    // A click in the workbench permits the helper to activate the selected client.
    #[link(name = "user32")]
    unsafe extern "system" {
        fn AllowSetForegroundWindow(process_id: u32) -> i32;
    }
    // SAFETY: the process ID belongs to the child that was just started.
    unsafe { AllowSetForegroundWindow(child.id()) };
    let started = Instant::now();
    while child.try_wait()?.is_none() {
        if started.elapsed() > Duration::from_secs(timeout) {
            let _ = child.kill();
            let _ = child.wait();
            bail!("客户端窗口响应超时，请重试");
        }
        std::thread::sleep(Duration::from_millis(80));
    }
    let output = child.wait_with_output()?;
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

#[cfg(windows)]
pub(super) fn open_antigravity(id: &str) -> Result<&'static str> {
    let _navigation = NAVIGATION
        .try_lock()
        .map_err(|_| anyhow::anyhow!("正在切换会话，请稍候"))?;
    let exe = client_program(&client_entry("", "Antigravity", ""))
        .context("找不到已安装的 Antigravity 客户端")?;
    let result = run_helper(
        include_str!("open-antigravity.ps1"),
        &[
            ("WM_AG_PROGRAM", exe.as_os_str()),
            ("WM_AG_CONVERSATION", std::ffi::OsStr::new(id)),
        ],
        30,
    )?;
    match result.as_str() {
        "OPEN" => Ok("已定位到 Antigravity 原对话"),
        "BACKGROUND" => Ok("已定位到 Antigravity 原对话，请点击任务栏查看"),
        "BUSY" => bail!("Antigravity 正在搜索，请关闭搜索框再试"),
        "MULTIPLE" => bail!("有多个窗口或匹配项，请在 Antigravity 中确认目标后重试"),
        "NOTFOUND" => bail!("未找到对应编号，请检查 Antigravity 会话是否仍可用"),
        "MISMATCH" => bail!("未能确认当前对话，请在 Antigravity 核对后再继续"),
        "WINDOW" => bail!("未找到 Antigravity 主窗口，请确认应用已打开并已登录"),
        "SEARCH" => bail!("找不到会话搜索，请展开 Antigravity 侧栏再试"),
        _ => bail!("未能定位原对话，请确认 Antigravity 已登录并关闭弹窗后重试"),
    }
}

#[cfg(not(windows))]
pub(super) fn open_antigravity(_id: &str) -> Result<&'static str> {
    bail!("此入口需要 Windows 客户端")
}
