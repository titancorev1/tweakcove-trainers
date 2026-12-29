#![windows_subsystem = "windows"]

mod config;
mod deploy;
mod security;
mod sha256;
mod steam;
mod ui;
mod win_api;
mod zip_util;

use crate::win_api::{
    bring_existing_window_to_front, is_webview2_installed, open_target, show_yes_no_dialog,
    try_acquire_single_instance,
};

const WEBVIEW2_BOOTSTRAPPER_URL: &str = "https://go.microsoft.com/fwlink/p/?LinkId=2124703";

fn main() {
    // Clean up leftover binary from a completed atomic self-update
    if let Ok(cur_exe) = std::env::current_exe() {
        let old_exe = cur_exe.with_extension("exe.old");
        if old_exe.is_file() {
            let _ = std::fs::remove_file(&old_exe);
        }
    }

    let is_updated_relaunch = std::env::args().any(|a| a == "--updated");
    let mut guard = try_acquire_single_instance();
    if guard.is_none() && is_updated_relaunch {
        for _ in 0..20 {
            std::thread::sleep(std::time::Duration::from_millis(120));
            guard = try_acquire_single_instance();
            if guard.is_some() {
                break;
            }
        }
    }
    let _guard = match guard {
        Some(g) => g,
        None => {
            bring_existing_window_to_front();
            return;
        }
    };

    if !is_webview2_installed() {
        if show_yes_no_dialog(
            "缺少 WebView2 运行环境",
            "TweakCove 需要系统内置的 Microsoft Edge WebView2 运行环境。\n\n是否立即下载微软官方在线安装包？（安装仅需约 10 秒）",
        ) {
            open_target(WEBVIEW2_BOOTSTRAPPER_URL);
        }
        return;
    }

    ui::run_ui();
}
