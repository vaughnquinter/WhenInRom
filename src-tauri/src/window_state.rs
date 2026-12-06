use crate::app_state::AppState;
use serde::{Deserialize, Serialize};
use std::path::Path;
use tauri::{Manager, PhysicalPosition, PhysicalSize, WebviewWindow, Window, WindowEvent};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WindowState {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub maximized: bool,
}

impl Default for WindowState {
    fn default() -> Self {
        Self {
            x: 0,
            y: 0,
            width: 1340,
            height: 860,
            maximized: false,
        }
    }
}

pub fn load_window_state(path: &Path) -> (WindowState, bool) {
    let loaded = std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str::<WindowState>(&s).ok());
    match loaded {
        Some(ws) => (ws, true),
        None => (WindowState::default(), false),
    }
}

pub fn restore_window_state(win: &WebviewWindow, initial_ws: &WindowState, has_saved_pos: bool) {
    if initial_ws.width >= 1000 && initial_ws.height >= 640 {
        let _ = win.set_size(PhysicalSize::new(initial_ws.width, initial_ws.height));
    }
    if has_saved_pos {
        let pos_visible = win
            .available_monitors()
            .map(|monitors| {
                monitors.iter().any(|m| {
                    let mp = m.position();
                    let ms = m.size();
                    initial_ws.x >= mp.x - 100
                        && initial_ws.y >= mp.y - 50
                        && initial_ws.x < mp.x + ms.width as i32 - 100
                        && initial_ws.y < mp.y + ms.height as i32 - 50
                })
            })
            .unwrap_or(false);
        if pos_visible {
            let _ = win.set_position(PhysicalPosition::new(initial_ws.x, initial_ws.y));
        }
    }
    if initial_ws.maximized {
        let _ = win.maximize();
    }
}

pub fn handle_window_event(window: &Window, event: &WindowEvent) {
    let state = window.state::<AppState>();
    match event {
        WindowEvent::Resized(size) => {
            let maximized = window.is_maximized().unwrap_or(false);
            if let Ok(mut ws) = state.window_state.lock() {
                ws.maximized = maximized;
                if !maximized && size.width >= 1000 && size.height >= 640 {
                    ws.width = size.width;
                    ws.height = size.height;
                }
            }
        }
        WindowEvent::Moved(pos) => {
            let maximized = window.is_maximized().unwrap_or(false);
            if !maximized {
                if let Ok(mut ws) = state.window_state.lock() {
                    ws.x = pos.x;
                    ws.y = pos.y;
                }
                if let Ok(mut has_pos) = state.window_state_has_pos.lock() {
                    *has_pos = true;
                }
            }
        }
        WindowEvent::CloseRequested { .. } => {
            let maximized = window.is_maximized().unwrap_or(false);
            if let Ok(mut ws) = state.window_state.lock() {
                ws.maximized = maximized;
                if let Ok(json) = serde_json::to_string_pretty(&*ws) {
                    let _ = std::fs::write(&state.paths.window_state_path, json);
                }
            }
        }
        _ => {}
    }
}
