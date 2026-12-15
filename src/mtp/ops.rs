//! M3-9 增删改：新建文件夹 / 重命名 / 删除。
//! 名称校验是纯逻辑（单测）；设备错误统一走 `MtpError::from_mtp` 三句式文案。
//! 不假设 root：删除/重命名权限以设备返回为准，拒收走三句式提示。

use mtp_rs::{MtpDevice, ObjectHandle};

use super::session::MtpError;

/// 纯逻辑：名称校验。返回 trim 后的名字；错误文案直接进状态栏。
pub fn validate_name(name: &str, existing: &[String]) -> Result<String, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("名称不能为空。".into());
    }
    if trimmed.contains('/') || trimmed.contains('\\') {
        return Err("名称不能包含路径分隔符。".into());
    }
    if trimmed == "." || trimmed == ".." {
        return Err("名称不合法。".into());
    }
    if existing.iter().any(|e| e == trimmed) {
        return Err(format!("当前目录已有同名项：{trimmed}"));
    }
    Ok(trimmed.to_string())
}

async fn storage_of(device: &MtpDevice, storage_id: u64) -> Result<mtp_rs::Storage, MtpError> {
    let storages = device.storages().await.map_err(MtpError::from_mtp)?;
    storages
        .into_iter()
        .find(|s| s.info().id.0 == storage_id)
        .ok_or(MtpError::Other {
            detail: "设备上没有该存储。".into(),
        })
}

/// 新建文件夹；错误转三句式字符串。
pub async fn create_folder(
    device: MtpDevice,
    storage_id: u64,
    parent: Option<ObjectHandle>,
    name: &str,
) -> Result<(), String> {
    let storage = storage_of(&device, storage_id)
        .await
        .map_err(|e| e.to_string())?;
    storage
        .create_folder(parent, name)
        .await
        .map_err(|e| MtpError::from_mtp(e).to_string())?;
    Ok(())
}

/// 重命名；新名冲突由设备拒收兜底，本地只校验非空/分隔符。
pub async fn rename(
    device: MtpDevice,
    storage_id: u64,
    handle: ObjectHandle,
    new_name: &str,
) -> Result<(), String> {
    let storage = storage_of(&device, storage_id)
        .await
        .map_err(|e| e.to_string())?;
    storage
        .rename(handle, new_name)
        .await
        .map_err(|e| MtpError::from_mtp(e).to_string())?;
    Ok(())
}

/// 删除单文件/空目录；非空目录设备会拒收，走三句式。
pub async fn delete(
    device: MtpDevice,
    storage_id: u64,
    handle: ObjectHandle,
) -> Result<(), String> {
    let storage = storage_of(&device, storage_id)
        .await
        .map_err(|e| e.to_string())?;
    storage
        .delete(handle)
        .await
        .map_err(|e| MtpError::from_mtp(e).to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::validate_name;

    #[test]
    fn validate_name_rules() {
        let existing = vec!["截图".to_string(), "a.jpg".to_string()];
        assert_eq!(validate_name(" 新目录 ", &existing).unwrap(), "新目录");
        assert!(validate_name("", &existing).is_err());
        assert!(validate_name("   ", &existing).is_err());
        assert!(validate_name("a/b", &existing).is_err());
        assert!(validate_name("..", &existing).is_err());
        assert!(validate_name("截图", &existing).is_err());
        assert_eq!(validate_name("new", &existing).unwrap(), "new");
    }
}
