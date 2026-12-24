//! Additional top-level chat windows, each running its own instance of the hosted web app.
//! Each window gets its own label (`chat-window-1`, `chat-window-2`, ...) so multiple chat
//! sessions can run side by side. Windows are hidden (not closed) when the user clicks the
//! close button, keeping the session alive.

use log::warn;
use std::sync::atomic::{AtomicU32, Ordering};
use tauri::{AppHandle, Manager, WebviewWindow};

use crate::{downloads, webview};

static CHAT_WINDOW_COUNTER: AtomicU32 = AtomicU32::new(1);

fn next_label() -> String {
    let n = CHAT_WINDOW_COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("chat-window-{n}")
}

pub fn build(app_handle: &AppHandle) -> tauri::Result<WebviewWindow> {
    let label = next_label();
    let version = app_handle.package_info().version.to_string();
    let window = tauri::WebviewWindowBuilder::new(app_handle, &label, webview::main_window_url());
    // Ephemeral storage also isolates WKWebView, where data_directory is unsupported.
    #[cfg(feature = "e2e-webdriver")]
    let window = window.incognito(true);
    let window = window
        .title("Lumo: Chat")
        .general_autofill_enabled(false)
        .visible(true)
        .inner_size(1200.0, 800.0)
        .prevent_overflow()
        .center()
        // Available synchronously before the hosted web app creates its API config.
        .initialization_script(format!(
            "window.lumoDesktopVersion = {};",
            serde_json::to_string(&version)?,
        ))
        .initialization_script(include_str!("../dist/scripts/connectors.js"))
        .initialization_script(include_str!("../dist/scripts/settings-hotkey.js"))
        .initialization_script(include_str!("../dist/scripts/account-identity.js"))
        .initialization_script(include_str!("../dist/scripts/schedules.js"))
        .initialization_script(include_str!("../dist/scripts/notifications.js"))
        .initialization_script(include_str!("../dist/scripts/skills.js"))
        .initialization_script(include_str!("../dist/scripts/quick-ask.js"))
        .initialization_script(include_str!("../dist/scripts/download-feedback.js"))
        .initialization_script(include_str!("../dist/scripts/file-handoff.js"))
        .initialization_script(include_str!("../dist/scripts/theme-reporter.js"))
        .initialization_script(include_str!("../dist/scripts/spellcheck-off.js"))
        .initialization_script(include_str!("../dist/scripts/new-chat-window.js"))
        .on_download(downloads::on_download)
        .disable_drag_drop_handler()
        .on_navigation({
            let app_handle = app_handle.clone();
            let label = label.clone();
            move |url| webview::handle_navigation(&app_handle, &label, url)
        })
        .on_new_window({
            let app_handle = app_handle.clone();
            let label = label.clone();
            move |url, _features| webview::handle_new_window(&app_handle, &label, &url)
        })
        .build()?;

    #[cfg(target_os = "linux")]
    allow_microphone(&window);
    #[cfg(target_os = "linux")]
    crate::file_handoff::install(&window);
    #[cfg(target_os = "macos")]
    crate::subframe_navigation::install(&window);
    #[cfg(target_os = "macos")]
    crate::microphone::install(&window);

    let app_handle = app_handle.clone();
    let label = label.clone();
    window.on_window_event(move |event| {
        if let tauri::WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            if let Err(e) = hide(&app_handle, &label) {
                warn!("failed to hide chat window {label}: {e}");
            }
        }
    });

    Ok(window)
}

#[cfg(target_os = "linux")]
fn allow_microphone(window: &WebviewWindow) {
    use webkit2gtk::glib::prelude::*;
    use webkit2gtk::{PermissionRequestExt, UserMediaPermissionRequestExt, WebViewExt as _};

    if let Err(e) = window.with_webview(|webview| {
        webview.inner().connect_permission_request(|view, request| {
            let Some(media) = request.downcast_ref::<webkit2gtk::UserMediaPermissionRequest>()
            else {
                return false;
            };
            let page = view.uri().and_then(|uri| uri.parse::<url::Url>().ok());
            let microphone_only = media.is_for_audio_device() && !media.is_for_video_device();
            if crate::microphone::grants(microphone_only, true, page.as_ref()) {
                media.allow();
            } else {
                media.deny();
            }
            true
        });
    }) {
        warn!("could not hook microphone permissions: {e}");
    }
}

/// Hides a chat window, keeping its session alive. Unlike the main window, hiding a chat window
/// does not hide the app from the Dock/taskbar.
fn hide(app_handle: &AppHandle, label: &str) -> Result<(), String> {
    let Some(window) = app_handle.get_window(label) else {
        return Ok(());
    };
    window.hide().map_err(|e| e.to_string())?;
    Ok(())
}

/// Show an existing chat window by label, creating it if it does not exist.
#[allow(dead_code)]
pub fn show_or_create(app_handle: &AppHandle, label: &str) -> Result<WebviewWindow, String> {
    if let Some(window) = app_handle.get_webview_window(label) {
        window.show().map_err(|e| e.to_string())?;
        window.unminimize().map_err(|e| e.to_string())?;
        window.set_focus().map_err(|e| e.to_string())?;
        return Ok(window);
    }
    build(app_handle).map_err(|e| e.to_string())
}

/// Create a new top-level chat window with a fresh dynamic label. Returns the label.
#[tauri::command]
pub fn create_chat_window(app_handle: AppHandle) -> Result<String, String> {
    if crate::updater::is_required(&app_handle) {
        return Err("Update Lumo to continue".to_string());
    }
    let window = build(&app_handle).map_err(|e| e.to_string())?;
    Ok(window.label().to_string())
}

#[cfg(test)]
mod tests {
    use super::next_label;

    #[test]
    fn labels_are_unique_and_prefixed() {
        let a = next_label();
        let b = next_label();
        assert_ne!(a, b);
        assert!(a.starts_with("chat-window-"));
        assert!(b.starts_with("chat-window-"));
    }
}
