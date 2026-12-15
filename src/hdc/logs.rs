//! M4-4 日志：`hilog -x` 全 buffer 非阻塞 dump（真机 8.2k 行 0.33s），客户端取 tail。
//! 不用 `-z n`：真机实测 `-z` 打完 tail 后继续阻塞 follow（`-x -z` 组合直接报 CODE -31）。

use std::time::{Duration, Instant};

use super::client::run;
use super::error::HdcError;

/// 默认 tail 行数（计划出口条件：500 行 <2s）。
pub const TAIL_DEFAULT: usize = 500;
pub const TIMEOUT: Duration = Duration::from_secs(15);

/// 一行 hilog：`12-14 15:38:26.707 10026 10026 E C02C02/PARAM: 消息`。
#[derive(Debug, Clone, PartialEq)]
pub struct LogLine {
    /// `MM-DD HH:MM:SS.mmm` 合并串。
    pub time: String,
    pub pid: String,
    pub tid: String,
    pub level: char,
    pub tag: String,
    pub message: String,
}

/// 级别排序：D<I<W<E<F；过滤口径「选中级别及以上」。
pub const fn level_rank(level: char) -> u8 {
    match level {
        'D' => 1,
        'I' => 2,
        'W' => 3,
        'E' => 4,
        'F' => 5,
        _ => 0,
    }
}

/// 纯逻辑：级别过滤；min 为 None 表示全部保留。
pub fn keep_level(level: char, min: Option<char>) -> bool {
    match min {
        None => true,
        Some(m) => level_rank(level) >= level_rank(m),
    }
}

/// 纯逻辑：解析单行 hilog；格式不符返回 None 丢弃（续行/错误行）。
pub fn parse_hilog_line(line: &str) -> Option<LogLine> {
    let mut it = line.split_whitespace();
    let date = it.next()?;
    let time = it.next()?;
    let pid = it.next()?;
    let tid = it.next()?;
    let lvl = it.next()?;
    let mut chars = lvl.chars();
    let level = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    if !matches!(level, 'D' | 'I' | 'W' | 'E' | 'F') {
        return None;
    }
    let tag_raw = it.next()?;
    if !tag_raw.ends_with(':') {
        return None;
    }
    let tag = tag_raw.trim_end_matches(':').to_string();
    let message = it.collect::<Vec<_>>().join(" ");
    Some(LogLine {
        time: format!("{date} {time}"),
        pid: pid.to_string(),
        tid: tid.to_string(),
        level,
        tag,
        message,
    })
}

/// fetch 结果：tail 行 + 解析行 + 耗时毫秒。
pub struct Fetch {
    pub lines: Vec<LogLine>,
    pub raw: String,
    pub elapsed_ms: u64,
}

/// 同步抓日志（D-003：调用方放后台执行器）。
pub fn fetch_logs(
    bin: &std::path::Path,
    serial: Option<&str>,
    tail: usize,
) -> Result<Fetch, HdcError> {
    let start = Instant::now();
    let mut args: Vec<&str> = Vec::new();
    if let Some(s) = serial {
        args.push("-t");
        args.push(s);
    }
    args.extend(["shell", "hilog", "-x"]);
    let out = run(bin, &args, TIMEOUT)?;
    let elapsed_ms = start.elapsed().as_millis() as u64;
    let all: Vec<&str> = out.lines().collect();
    let from = all.len().saturating_sub(tail);
    let raw = all[from..].join("\n");
    let lines = all[from..]
        .iter()
        .filter_map(|l| parse_hilog_line(l))
        .collect();
    Ok(Fetch {
        lines,
        raw,
        elapsed_ms,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_valid_line() {
        let line = parse_hilog_line(
            "12-14 15:38:26.707 10026 10026 E C02C02/PARAM: Forbid to read parameter musl.log.enable",
        )
        .expect("应解析成功");
        assert_eq!(line.level, 'E');
        assert_eq!(line.tag, "C02C02/PARAM");
        assert_eq!(line.pid, "10026");
        assert_eq!(line.time, "12-14 15:38:26.707");
        assert!(line.message.starts_with("Forbid to read"));
    }

    #[test]
    fn parse_rejects_garbage_and_multiline_continuations() {
        assert!(
            parse_hilog_line("Mutlti commands can't be used in combination [CODE: -31]").is_none()
        );
        assert!(parse_hilog_line("    at foo (bar.js:1:1)").is_none());
        assert!(parse_hilog_line("12-14 15:38:26.707 1 2 X TAG: msg").is_none());
        assert!(parse_hilog_line("12-14 15:38:26.707 1 2 E TAG msg").is_none());
    }

    #[test]
    fn level_filter_keeps_selected_and_above() {
        assert!(keep_level('E', None));
        assert!(!keep_level('D', Some('W')));
        assert!(keep_level('F', Some('W')));
        assert!(keep_level('W', Some('W')));
    }
}
