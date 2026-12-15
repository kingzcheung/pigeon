//! MTP 数据面封装：futures-lite `block_on`，对外暴露同步 API（AGENTS 约定）。
//! M3 实现会话管理、目录列表与传输；禁止引入 tokio。

pub mod list;
pub mod ops;
pub mod session;
pub mod transfer;
