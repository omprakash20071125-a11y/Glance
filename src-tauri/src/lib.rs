mod commands;
mod config;
mod domain;
mod errors;
mod services;
mod state;

use state::AppState;
use tauri::{Manager, WindowEvent};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state != ShortcutState::Pressed {
                        return;
                    }

                    if let Err(error) = commands::interaction::handle_shortcut_pressed(app) {
                        eprintln!("Could not handle Glance shortcut: {}", error.message);
                    }
                })
                .build(),
        )
        .setup(|app| {
            app.manage(AppState::new(app.handle()));

            let state = app.state::<AppState>();

            if let Ok(settings) = state.app_config.get()
                && settings.welcome_acknowledged
                && settings.setup_completed
                && let Some(main_window) = app.get_webview_window("main")
            {
                let _ = main_window.hide();
            }

            commands::interaction::install_recording_event_sink(app.handle(), &state);

            commands::interaction::install_whisper_model_event_sink(app.handle(), &state);

            // Initialize the local Whisper model in the background.
            let startup_app = app.handle().clone();

            tauri::async_runtime::spawn(async move {
                let state = startup_app.state::<AppState>();
                let status = state.initialize_whisper_model().await;

                if status.state != crate::domain::capture::WhisperModelState::Ready {
                    eprintln!("Whisper model not ready: {}", status.message);
                }
            });

            let shortcut = "CommandOrControl+Shift+S"
                .parse::<Shortcut>()
                .expect("Glance global shortcut must be valid");

            app.global_shortcut().register(shortcut)?;

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::example::example_echo,
            commands::capture::capture_monitor,
            commands::capture::recapture_monitor,
            commands::capture::get_capture_state,
            commands::capture::get_pending_capture,
            commands::capture::discard_pending_capture,
            commands::capture::cancel_capture,
            commands::capture::finalize_capture_full,
            commands::interaction::start_interaction,
            commands::interaction::acknowledge_interaction_ready,
            commands::interaction::cancel_interaction,
            commands::interaction::get_interaction_state,
            commands::interaction::stop_recording,
            commands::interaction::get_recording_state,
            commands::interaction::load_whisper_model,
            commands::interaction::get_whisper_model_status,
            commands::interaction::initialize_whisper_model,
            commands::interaction::submit_interaction_question,
            commands::interaction::get_ollama_status,
            commands::palette::show_palette,
            commands::palette::hide_palette,
            commands::palette::toggle_palette,
            commands::palette::is_palette_open,
            commands::palette::resize_palette,
            commands::settings::get_app_settings,
            commands::settings::check_screen_access,
            commands::settings::check_microphone_access,
            commands::settings::acknowledge_welcome,
            commands::settings::complete_setup,
            commands::settings::quit_application,
        ])
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let label = window.label();
                if label == "main" || label == "palette" {
                    api.prevent_close();
                    if let Err(error) = window.hide() {
                        eprintln!("Could not hide {label} window on close request: {error}");
                    }
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_harness_smoke() {
        assert_eq!(2_usize, "ab".len());
    }
}
