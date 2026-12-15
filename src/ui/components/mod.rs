//! 基础组件库（M1-5，计划 5.3）。约定：
//! - 只用 `theme.rs` 语义 token，禁止硬编码色值（check.sh 守卫）；
//! - hover/active 伪态用 gpui `.hover()/.active()`，需要 `.id()` 进 Stateful 才生效；
//! - 回调统一 `Box<dyn Fn(&mut App) + 'static>`，调用方在闭包里 clone Entity 回写视图。
#![allow(dead_code)] // 组件库先于页面接线（M2-M4 逐里程碑接入）；全部接线后移除本行。

pub mod button;
pub mod cards;
pub mod controls;
pub mod data;
pub mod feedback;
pub mod nav;
pub mod text_input;

/// 组件回调：调用方负责 clone 视图 Entity 并 `update`。
pub type ClickCb = Box<dyn Fn(&mut gpui::App) + 'static>;
/// 开关回调：参数为翻转后的新值。
pub type ToggleCb = Box<dyn Fn(bool, &mut gpui::App) + 'static>;
/// 面包屑回退回调：参数为被点击项下标。
pub type CrumbCb = std::rc::Rc<dyn Fn(usize, &mut gpui::App) + 'static>;
