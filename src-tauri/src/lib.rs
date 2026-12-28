mod commands;
mod domain;
mod errors;
mod services;
mod state;

use state::AppState;
use tauri::Manager;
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
        .manage(AppState::default())
        .setup(|app| {
            let state = app.state::<AppState>();
            commands::interaction::install_recording_event_sink(app.handle(), &state);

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
            commands::interaction::submit_interaction_question,
            commands::interaction::get_ollama_status,
        ])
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
