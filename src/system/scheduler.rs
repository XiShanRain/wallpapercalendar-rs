//! 0 点自动刷新计划任务（schtasks.exe）

use anyhow::{Result, bail};
use std::process::Command;

const TASK_NAME: &str = "WallPaperMonthlyCalendar";

pub fn task_exists() -> bool {
    Command::new("schtasks")
        .args(["/Query", "/TN", TASK_NAME])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub fn create_midnight_task(exe_path: &str) -> Result<()> {
    let trigger = format!("\"{exe_path}\" -a");
    let out = Command::new("schtasks")
        .args(["/Create", "/TN", TASK_NAME, "/TR", &trigger, "/SC", "DAILY", "/ST", "00:00", "/F"])
        .output()?;
    if out.status.success() {
        Ok(())
    } else {
        bail!("创建计划任务失败: {}", String::from_utf8_lossy(&out.stderr))
    }
}

pub fn delete_task() -> Result<()> {
    if !task_exists() { return Ok(()); }
    let out = Command::new("schtasks")
        .args(["/Delete", "/TN", TASK_NAME, "/F"])
        .output()?;
    if out.status.success() {
        Ok(())
    } else {
        bail!("删除计划任务失败: {}", String::from_utf8_lossy(&out.stderr))
    }
}
