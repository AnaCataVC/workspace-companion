use crate::tray::{hide_main_window, suspend_if_hidden, PanelState};
use tauri::{AppHandle, Manager, State};

/// Syncs the frontend's pin toggle and "a modal, scan, or action is in progress" flag into the
/// panel state, keeps the pinned panel above other windows, and suspends WebView2 memory once
/// background work completes while the window is hidden.
#[tauri::command]
pub fn set_panel_state(
    app: AppHandle,
    state: State<'_, PanelState>,
    pinned: bool,
    busy: bool,
) -> Result<(), String> {
    let was_busy = state.set(pinned, busy);
    if let Some(window) = app.get_webview_window("main") {
        window
            .set_always_on_top(pinned)
            .map_err(|e| e.to_string())?;
    }
    if was_busy && !busy {
        suspend_if_hidden(&app);
    }
    Ok(())
}

#[tauri::command]
pub fn hide_panel(app: AppHandle) {
    hide_main_window(&app);
}
