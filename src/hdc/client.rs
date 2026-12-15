//! hdc 同步调用封装（std::process）。
//! 只能在后台线程调用（GPUI 的 `background_spawn`）；UI 前台禁止阻塞。

use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use super::error::HdcError;

/// 轮询子进程状态的间隔。hdc 命令都是短任务，20ms 足够灵敏。
const POLL_INTERVAL: Duration = Duration::from_millis(20);

/// 运行 `hdc <args>`，超时则杀掉进程，返回 stdout（UTF-8 无损转换）。
pub fn run(bin: &Path, args: &[&str], timeout: Duration) -> Result<String, HdcError> {
    let label = format!("hdc {}", args.join(" "));
    let mut child = Command::new(bin)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| HdcError::CommandFailed {
            cmd: label.clone(),
            code: None,
            stderr: e.to_string(),
        })?;

    // stdout/stderr 都用独立线程抽干：输出超过管道缓冲区（如 hilog 大输出）时
    // 不抽干会死锁；stderr 即使成功也要排空，否则子进程可能阻塞。
    let (stdout_tx, stdout_rx) = std::sync::mpsc::channel();
    if let Some(pipe) = child.stdout.take() {
        std::thread::spawn(move || {
            let mut sink = Vec::new();
            let _ = read_to_end(pipe, &mut sink);
            let _ = stdout_tx.send(sink);
        });
    }
    let (stderr_tx, stderr_rx) = std::sync::mpsc::channel();
    if let Some(pipe) = child.stderr.take() {
        std::thread::spawn(move || {
            let mut sink = Vec::new();
            let _ = read_to_end(pipe, &mut sink);
            let _ = stderr_tx.send(sink);
        });
    }

    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(POLL_INTERVAL),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(HdcError::Timeout {
                    cmd: label,
                    secs: timeout.as_secs(),
                });
            }
            Err(e) => {
                return Err(HdcError::CommandFailed {
                    cmd: label,
                    code: None,
                    stderr: e.to_string(),
                });
            }
        }
    };

    // 进程已退出、管道已关闭，读线程必然会发送结果，这里只是短暂等待。
    let stderr = stderr_rx.recv().unwrap_or_default();
    if !status.success() {
        return Err(HdcError::CommandFailed {
            cmd: label,
            code: status.code(),
            stderr: String::from_utf8_lossy(&stderr).trim().to_string(),
        });
    }
    let stdout = stdout_rx.recv().unwrap_or_default();
    let stdout_text = String::from_utf8_lossy(&stdout).into_owned();
    // hdc 怪癖：部分失败（如 need connect-key）退出码仍为 0，但 stdout 是 [Fail]…；
    // 不守卫会把失败当成功（M2-4 重启实测踩到）。
    if stdout_text.trim_start().starts_with("[Fail]") {
        return Err(HdcError::CommandFailed {
            cmd: label,
            code: Some(0),
            stderr: stdout_text.trim().to_string(),
        });
    }
    Ok(stdout_text)
}

fn read_to_end<R: std::io::Read>(mut reader: R, sink: &mut Vec<u8>) -> std::io::Result<usize> {
    reader.read_to_end(sink)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_echoes_stdout() {
        // 用 /bin/echo 代替 hdc 验证管道与超时机制本身
        let got = run(Path::new("/bin/echo"), &["hello"], Duration::from_secs(3));
        assert_eq!(got.unwrap().trim(), "hello");
    }

    #[test]
    fn run_reports_failure_with_stderr() {
        // /bin/sh 非 0 退出且写 stderr
        let got = run(
            Path::new("/bin/sh"),
            &["-c", "echo boom >&2; exit 3"],
            Duration::from_secs(3),
        );
        match got {
            Err(HdcError::CommandFailed { code, stderr, .. }) => {
                assert_eq!(code, Some(3));
                assert_eq!(stderr, "boom");
            }
            other => panic!("期望 CommandFailed，实际 {other:?}"),
        }
    }

    #[test]
    fn run_kills_on_timeout() {
        let started = Instant::now();
        let got = run(
            Path::new("/bin/sh"),
            &["-c", "sleep 30"],
            Duration::from_millis(200),
        );
        assert!(started.elapsed() < Duration::from_secs(5));
        assert!(matches!(got, Err(HdcError::Timeout { .. })));
    }

    /// hdc 怪癖：[Fail] 输出时退出码仍为 0，必须判失败（M2-4 实测踩到）。
    #[test]
    fn run_treats_fail_prefix_as_failure() {
        let got = run(
            Path::new("/bin/sh"),
            &["-c", "echo '[Fail]ExecuteCommand need connect-key?'"],
            Duration::from_secs(3),
        );
        match got {
            Err(HdcError::CommandFailed { code, stderr, .. }) => {
                assert_eq!(code, Some(0));
                assert!(stderr.starts_with("[Fail]"));
            }
            other => panic!("期望 CommandFailed，实际 {other:?}"),
        }
    }
}
