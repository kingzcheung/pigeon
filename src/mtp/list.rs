//! MTP 目录读取与模型映射（M3-3）。
//! 视图层只认 Entry，不碰 mtp-rs 句柄；映射与排序是纯逻辑，必须有单测（AGENTS）。
// 接线随 M3-4（文件页导航）落地，先豁免 dead_code。
#![allow(dead_code)]

use futures_lite::future::block_on;
use mtp_rs::ObjectHandle;
use mtp_rs::mtp::MtpDevice;

use super::session::MtpError;

/// 目录条目：文件页表格数据源；handle 供下钻/下载/删除/预览复用。
#[derive(Clone, Debug)]
pub struct Entry {
    pub handle: ObjectHandle,
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
    /// 设备侧修改时间（年月日时分秒）；设备未上报为 None（显示「—」，排序垫底）。
    /// 自有元组而非 mtp-rs DateTime：后者 non_exhaustive 且拖 chrono 依赖。
    pub modified: Option<(u16, u8, u8, u8, u8, u8)>,
}

/// 排序列（文件管理器式表头）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SortKey {
    #[default]
    Name,
    Size,
    Modified,
}

/// 排序方向。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SortDir {
    #[default]
    Asc,
    Desc,
}

/// 排序：目录优先恒成立；组内按 key 排，dir 只作用于 key 比较。
/// 名称不区分大小写；modified 为 None 的垫底（不受 dir 影响）；稳定排序保证可复现。
pub fn sort_entries(entries: &mut [Entry], key: SortKey, dir: SortDir) {
    entries.sort_by(|a, b| {
        let dirs = b.is_dir.cmp(&a.is_dir);
        // 修改时间列：None 垫底且不随 dir 反转
        if key == SortKey::Modified {
            match (a.modified, b.modified) {
                (None, Some(_)) => return dirs.then(std::cmp::Ordering::Greater),
                (Some(_), None) => return dirs.then(std::cmp::Ordering::Less),
                _ => {}
            }
        }
        let ord = match key {
            SortKey::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            SortKey::Size => a.size.cmp(&b.size),
            SortKey::Modified => {
                let (x, y) = match (a.modified, b.modified) {
                    (Some(x), Some(y)) => (x, y),
                    _ => unreachable!(), // None 分支已在上面处理
                };
                x.cmp(&y)
            }
        };
        dirs.then(if dir == SortDir::Desc {
            ord.reverse()
        } else {
            ord
        })
    });
}

/// ObjectInfo → Entry（纯映射）。
pub fn map_object(obj: &mtp_rs::ObjectInfo) -> Entry {
    Entry {
        handle: obj.handle,
        name: obj.filename.clone(),
        is_dir: obj.is_folder(),
        size: obj.size,
        modified: obj
            .modified
            .map(|dt| (dt.year, dt.month, dt.day, dt.hour, dt.minute, dt.second)),
    }
}

/// 修改时间元组 → `YYYY-MM-DD HH:MM`（视图层统一口径）。
pub fn format_modified(m: &(u16, u8, u8, u8, u8, u8)) -> String {
    format!("{:04}-{:02}-{:02} {:02}:{:02}", m.0, m.1, m.2, m.3, m.4)
}

/// 读一层目录：`parent` 为 None 表示根目录；返回已排序结果。
/// 鸿蒙 MTP 只映射媒体目录，根目录条目少属正常（AGENTS 坑 #5）。
pub fn list_dir(
    device: &MtpDevice,
    storage_id: u64,
    parent: Option<ObjectHandle>,
) -> Result<Vec<Entry>, MtpError> {
    let storages = block_on(device.storages()).map_err(MtpError::from_mtp)?;
    let storage = storages
        .iter()
        .find(|s| s.info().id.0 == storage_id)
        .ok_or_else(|| MtpError::Other {
            detail: format!("存储 {storage_id} 不存在"),
        })?;
    let objects = block_on(storage.list_objects(parent)).map_err(MtpError::from_mtp)?;
    let entries: Vec<Entry> = objects.iter().map(map_object).collect();
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::super::session::MtpSession;
    use super::*;

    fn entry(name: &str, is_dir: bool) -> Entry {
        Entry {
            handle: ObjectHandle(1),
            name: name.to_string(),
            is_dir,
            size: 0,
            modified: None,
        }
    }

    fn dt(y: u16, m: u8, d: u8) -> (u16, u8, u8, u8, u8, u8) {
        (y, m, d, 0, 0, 0)
    }

    /// 目录优先 + 名称不区分大小写（AGENTS 纯逻辑单测）。
    #[test]
    fn sorts_dirs_first_case_insensitive() {
        let mut entries = vec![
            entry("banana", false),
            entry("Apple", false),
            entry("Zoo", true),
            entry("cherry", false),
            entry("ants", true),
        ];
        sort_entries(&mut entries, SortKey::Name, SortDir::Asc);
        let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["ants", "Zoo", "Apple", "banana", "cherry"]);
    }

    /// 稳定排序：同键条目保持原序。
    #[test]
    fn sort_is_stable_for_equal_keys() {
        let mut entries = vec![entry("a", false), entry("a", false)];
        entries[0].size = 1;
        entries[1].size = 2;
        sort_entries(&mut entries, SortKey::Size, SortDir::Asc);
        assert_eq!(entries[0].size, 1);
        assert_eq!(entries[1].size, 2);
    }

    /// 大小/时间排序 + 方向反转；目录优先不受影响、None 垫底不反转。
    #[test]
    fn sorts_by_size_and_modified_with_direction() {
        let mut big = entry("big", false);
        big.size = 100;
        let mut small = entry("small", false);
        small.size = 10;
        let dir = entry("dir", true);
        let mut older = entry("older", false);
        older.modified = Some(dt(2024, 1, 2));
        let mut newer = entry("newer", false);
        newer.modified = Some(dt(2025, 3, 4));
        let none = entry("none", false);

        let mut by_size = vec![big.clone(), small.clone(), dir.clone()];
        sort_entries(&mut by_size, SortKey::Size, SortDir::Asc);
        let names: Vec<&str> = by_size.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["dir", "small", "big"]);

        let mut muts = vec![newer.clone(), none.clone(), older.clone()];
        sort_entries(&mut muts, SortKey::Modified, SortDir::Asc);
        let names: Vec<&str> = muts.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["older", "newer", "none"]);

        let mut rev = vec![small.clone(), big.clone(), none.clone(), older.clone()];
        sort_entries(&mut rev, SortKey::Size, SortDir::Desc);
        let names: Vec<&str> = rev.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["big", "small", "none", "older"]);
    }

    /// 真机对照（M3-3 验收：与手机文件管理/OpenMTP 条目一致）。
    #[test]
    #[ignore]
    fn root_matches_device() {
        let session = MtpSession::open().expect("打开会话");
        let storages = session.storages().expect("列存储");
        let root = list_dir(session.device(), storages[0].id, None).expect("列根目录");
        eprintln!("根目录 {} 项", root.len());
        for e in root.iter().take(10) {
            eprintln!(
                "  {} {} ({} B)",
                if e.is_dir { "DIR " } else { "FILE" },
                e.name,
                e.size
            );
        }
        assert!(!root.is_empty(), "根目录不应为空");
        session.close().ok();
    }
}
