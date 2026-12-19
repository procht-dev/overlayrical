mod autostart;
mod coordinator;
mod fonts;
mod foreground;
mod lyrics;
mod media;
mod shortcut;
mod single_instance;
mod state;
mod tray;
mod updater;
mod window;

use coordinator::MediaCoordinatorState;
use state::OverlayState;
use tauri::{Emitter, RunEvent};
use updater::UpdaterState;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Enforce single active instance BEFORE initializing WebView2, tray icons, or hotkeys.
    // If another Overlayrical instance is already running, signal it to reveal Edit Mode and exit.
    let Some(instance_guard) = single_instance::acquire() else {
        return;
    };

    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_store::Builder::default().build())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build());

    #[cfg(feature = "updater")]
    let builder = builder.plugin(tauri_plugin_updater::Builder::new().build());

    let app = builder
        .manage(instance_guard)
        .manage(OverlayState::new())
        .manage(MediaCoordinatorState::new())
        .manage(UpdaterState::new())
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
            window::apply_window_bounds,
            window::get_main_window_bounds,
            window::open_external_url,
            autostart::get_auto_start_enabled,
            autostart::set_auto_start_enabled,
            updater::get_update_state,
            updater::check_for_updates,
            updater::install_available_update,
            updater::dismiss_update_version,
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
        ])
        .setup(|app| {
            let handle = app.handle();
            tray::setup_tray(handle)?;

            // Restore saved window bounds & custom shortcut from settings.json if present.
            let configured_shortcut = window::restore_saved_settings(handle);

            // Default Windows startup to On once on first launch of an installed build.
            autostart::ensure_default_enabled(handle);

            // Register global shortcut (non-fatal if already owned by another app).
            let status = shortcut::register_toggle_shortcut(handle, &configured_shortcut);
            if let Some(ref err) = status.shortcut_error {
                eprintln!("[overlayrical] global shortcut warning: {err}");
            }

            // Enforce initial Locked (click-through) state on the overlay window.
            let initial_status = window::apply_lock_state(handle, true)
                .unwrap_or_else(|_| status.clone());
            let _ = handle.emit(state::EVENT_MODE_CHANGED, &initial_status);

            // Start OS media tracking + LRCLIB lyrics coordinator + foreground, single-instance & update checks.
            coordinator::start_coordinator(handle);
            foreground::start_foreground_watcher(handle);
            single_instance::start_wakeup_listener(handle);
            updater::start_background_check(handle);

            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building Overlayrical Tauri application");

    app.run(|app_handle, event| {
        if let RunEvent::Exit = event {
            window::cancel_settings_destroy();
            window::cancel_topmost_reassert();
            shortcut::unregister_all(app_handle);
            coordinator::shutdown(app_handle);
            foreground::stop_foreground_watcher();
            single_instance::shutdown(app_handle);
        }
    });
}
