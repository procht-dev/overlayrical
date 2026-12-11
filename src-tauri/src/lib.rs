mod coordinator;
mod fonts;
mod foreground;
mod lyrics;
mod media;
mod shortcut;
mod state;
mod tray;
mod window;

use coordinator::MediaCoordinatorState;
use state::OverlayState;
use tauri::{Emitter, RunEvent};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_store::Builder::default().build())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .manage(OverlayState::new())
        .manage(MediaCoordinatorState::new())
        .invoke_handler(tauri::generate_handler![
            window::get_overlay_status,
            window::set_locked,
            window::toggle_locked,
            window::hide_overlay,
            window::update_global_shortcut,
            window::toggle_settings_window,
            window::close_settings_window,
            window::get_settings_tab,
            window::set_settings_tab,
            window::reposition_settings_window,
            window::apply_dock_mode,
            window::apply_window_bounds,
            window::get_main_window_bounds,
            foreground::get_foreground_app,
            foreground::list_running_apps,
            fonts::list_system_fonts,
            fonts::list_imported_fonts,
            fonts::import_font_file,
            fonts::read_imported_font_bytes,
            fonts::delete_imported_font,
            coordinator::get_media_state,
            coordinator::get_current_lyrics,
            coordinator::search_lyrics_candidates,
            coordinator::select_lyrics_candidate,
            coordinator::apply_custom_lrc,
            coordinator::clear_lyrics_override,
            coordinator::set_track_offset,
            coordinator::set_romanization_enabled,
            coordinator::get_active_provider,
            coordinator::set_media_provider,
            coordinator::get_spotify_auth_status,
            coordinator::start_spotify_login,
            coordinator::logout_spotify,
        ])
        .setup(|app| {
            let handle = app.handle();
            tray::setup_tray(handle)?;

            // Restore saved window bounds & custom shortcut from settings.json if present.
            let configured_shortcut = window::restore_saved_settings(handle);

            // Register global shortcut (non-fatal if already owned by another app).
            let status = shortcut::register_toggle_shortcut(handle, &configured_shortcut);
            if let Some(ref err) = status.shortcut_error {
                eprintln!("[overlayrical] global shortcut warning: {err}");
            }

            // Enforce initial Locked (click-through) state on the overlay window.
            let initial_status = window::apply_lock_state(handle, true)
                .unwrap_or_else(|_| status.clone());
            let _ = handle.emit(state::EVENT_MODE_CHANGED, &initial_status);

            // Start OS media tracking + LRCLIB lyrics coordinator + foreground watcher.
            coordinator::start_coordinator(handle);
            foreground::start_foreground_watcher(handle);

            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building Overlayrical Tauri application");

    app.run(|app_handle, event| {
        if let RunEvent::Exit = event {
            shortcut::unregister_all(app_handle);
            coordinator::shutdown(app_handle);
            foreground::stop_foreground_watcher();
        }
    });
}
