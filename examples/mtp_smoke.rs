//! M0-7 MTP 冒烟测试：打开第一台 MTP 设备，列存储与根目录，下载一个 <10MB 的小文件。
//! 验证 mtp-rs 能否连上 Mate 80（整个计划最大的未验证假设，见开发计划 M0-7）。
//! 运行：`cargo run --example mtp_smoke`（需真机已连接并解锁）。
//! 用 futures-lite `block_on`，不引入 tokio（AGENTS 硬性规则）。

use std::time::Instant;

use mtp_rs::ByteRange;
use mtp_rs::mtp::MtpDevice;

fn main() {
    match futures_lite::future::block_on(smoke()) {
        Ok(()) => println!("\n冒烟通过：mtp-rs 可连接该设备并完成列表与下载"),
        Err(e) => {
            eprintln!("\n冒烟失败: {e}");
            if e.downcast_ref::<mtp_rs::Error>()
                .is_some_and(|m| m.is_exclusive_access())
            {
                eprintln!(
                    "设备被其他程序占用。照片.app、OpenMTP 会抢占 MTP。\n\
                     现在做什么：退出这些程序，或执行 `pkill -9 ptpcamerad` 后重试。"
                );
            }
            std::process::exit(1);
        }
    }
}

async fn smoke() -> Result<(), Box<dyn std::error::Error>> {
    // 1. USB 层枚举（不打开连接）；返回 Result，失败直接抛出
    let enumerated = MtpDevice::list_devices()?;
    println!("USB 枚举到 {} 个 MTP 设备", enumerated.len());
    for d in &enumerated {
        println!(
            "  vid={:04x} pid={:04x} serial={:?} product={:?}",
            d.vendor_id, d.product_id, d.serial_number, d.product
        );
    }
    if enumerated.is_empty() {
        return Err("未枚举到 MTP 设备：检查数据线（是否只充电）与手机解锁状态".into());
    }

    // 2. 打开独占连接。
    // 实测：Mate 80 的 MTP 会话跨宿主进程保持打开，mtp-rs 默认的
    // close-and-reopen 策略在它身上失败（CloseSession 被拒，重试仍
    // SessionAlreadyOpen），改用它为这类设备提供的 reuse_existing_session。
    let device = MtpDevice::builder()
        .reuse_existing_session(1)
        .open_first()
        .await?;
    let info = device.device_info();
    println!(
        "已连接: manufacturer={} model={} serial={:?} version={:?}",
        info.manufacturer, info.model, info.serial_number, info.device_version
    );

    // 3. 存储与容量（概览页数据源）
    let storages = device.storages().await?;
    for s in &storages {
        let info = s.info();
        println!(
            "存储: {} | 总容量 {} B | 可用 {} B | 可写 {}",
            info.description, info.total_capacity, info.free_space, info.is_writable
        );
    }
    let storage = storages.first().ok_or("设备没有可用存储")?;

    // 4. 根目录列表（文件页数据源；鸿蒙只映射媒体目录，条目少属正常）
    let objects = storage.list_objects(None).await?;
    println!("\n根目录 {} 项：", objects.len());
    for obj in objects.iter().take(30) {
        let kind = if obj.is_folder() { "DIR " } else { "FILE" };
        println!("  {kind} {} ({} B)", obj.filename, obj.size);
    }

    // 5. 下载一个 <10MB 的文件，校验字节数。
    // 鸿蒙 MTP 只映射媒体目录，根目录通常全是文件夹，
    // 所以逐层下钻：根目录 → DCIM/Download/Music 等子目录。
    let mut candidates: Vec<mtp_rs::ObjectInfo> =
        objects.iter().filter(|o| o.is_file()).cloned().collect();
    if candidates.is_empty() {
        for folder in objects.iter().filter(|o| o.is_folder()) {
            let children = storage.list_objects(Some(folder.handle)).await?;
            candidates.extend(children.into_iter().filter(|o| o.is_file()));
            if !candidates.is_empty() {
                break;
            }
        }
    }
    let target = candidates
        .iter()
        .find(|o| o.size > 0 && o.size < 10 * 1024 * 1024)
        .or_else(|| candidates.first());
    match target {
        Some(obj) => {
            if obj.size >= 10 * 1024 * 1024 {
                println!(
                    "\n找到文件 {} ({} B)，超过 10MB，仅列表验证",
                    obj.filename, obj.size
                );
                return Ok(());
            }
            println!("\n下载 {} ({} B)…", obj.filename, obj.size);
            let start = Instant::now();
            let mut download = storage.download(obj.handle, ByteRange::Full).await?;
            let mut data = Vec::with_capacity(obj.size as usize);
            while let Some(chunk) = download.next_chunk().await {
                data.extend_from_slice(&chunk?);
            }
            let elapsed = start.elapsed().as_secs_f64().max(1e-9);
            let out = std::env::temp_dir().join(format!("pigeon-mtp-smoke-{}", obj.filename));
            std::fs::write(&out, &data)?;
            assert_eq!(
                data.len() as u64,
                obj.size,
                "下载字节数与声明不符：{} != {}",
                data.len(),
                obj.size
            );
            println!(
                "完成: {} B，{:.1} MB/s，已存 {}",
                data.len(),
                data.len() as f64 / 1e6 / elapsed,
                out.display()
            );
        }
        None => println!("\n子目录里也没有可下载的文件，列表验证通过"),
    }
    Ok(())
}
