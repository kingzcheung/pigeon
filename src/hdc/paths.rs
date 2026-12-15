//! hdc 可执行文件探测。
//! 顺序（D-003）：`HDC_BIN` 环境变量 → DevEco Studio 默认路径 → `PATH`。
//! 首版不内置 hdc 二进制（体积与许可证待核，见 Q1）。

use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

/// 设置页的 hdc 覆盖槽：进程级单例，`find_hdc()` 最优先读它。
/// 用全局槽是为了让六处后台 spawn 调用点不改签名就即时生效（M4-5「修改即时生效」）。
static OVERRIDE: OnceLock<Mutex<Option<PathBuf>>> = OnceLock::new();

/// 设置覆盖（None = 恢复自动探测）；写盘失败由调用方记 save_error，这里只改内存槽。
pub fn set_hdc_override(path: Option<PathBuf>) {
    let slot = OVERRIDE.get_or_init(|| Mutex::new(None));
    if let Ok(mut guard) = slot.lock() {
        *guard = path;
    }
}

fn current_override() -> Option<PathBuf> {
    let slot = OVERRIDE.get_or_init(|| Mutex::new(None));
    slot.lock().ok().and_then(|guard| guard.clone())
}

/// DevEco Studio 默认安装时的 hdc 位置（已按本机实测路径写死）。
pub const DEVECO_DEFAULT: &str =
    "/Applications/DevEco-Studio.app/Contents/sdk/default/openharmony/toolchains/hdc";

/// 按探测顺序找出第一个可执行的 hdc。
pub fn find_hdc() -> Option<PathBuf> {
    // 设置页覆盖最优先（用户显式指定压过环境变量与默认路径）。
    if let Some(override_path) = current_override().filter(|p| is_executable_file(p)) {
        return Some(override_path);
    }
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(from_env) = std::env::var("HDC_BIN") {
        candidates.push(PathBuf::from(from_env));
    }
    candidates.push(PathBuf::from(DEVECO_DEFAULT));
    candidates.extend(path_candidates());
    first_executable(candidates.iter())
}

/// `PATH` 里逐个目录拼出 `hdc` 候选。目录数量少，收集成 Vec 避开 split_paths 的生命周期约束。
fn path_candidates() -> impl Iterator<Item = PathBuf> {
    let mut candidates = Vec::new();
    if let Some(path) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path) {
            candidates.push(dir.join("hdc"));
        }
    }
    candidates.into_iter()
}

/// 纯函数：从候选路径里挑第一个「存在且可执行」的（便于单测注入）。
fn first_executable<P: AsRef<Path>>(candidates: impl IntoIterator<Item = P>) -> Option<PathBuf> {
    candidates
        .into_iter()
        .find(|candidate| is_executable_file(candidate.as_ref()))
        .map(|candidate| candidate.as_ref().to_path_buf())
}

fn is_executable_file(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path)
        .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_first_executable_candidate() {
        // /bin/ls 在 macOS 上必然存在且可执行；不存在的路径应被跳过
        let got = first_executable([Path::new("/nonexistent/hdc"), Path::new("/bin/ls")]);
        assert_eq!(got, Some(PathBuf::from("/bin/ls")));
    }

    #[test]
    fn returns_none_when_all_missing() {
        let got = first_executable([Path::new("/nonexistent/a"), Path::new("/nonexistent/b")]);
        assert_eq!(got, None);
    }
}
