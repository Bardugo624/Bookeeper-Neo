//! The commands of the page, one file per area (`CONTRATTO.md` §3).
//!
//! Each command is a thin `#[tauri::command]` that calls a `…_impl(&AppState, …)`, so tests
//! call the function without Tauri.

pub mod account;
pub mod app;
pub mod install;
pub mod ops;
pub mod probe;
pub mod release;
pub mod servers;
pub mod ssh;
pub mod update;
