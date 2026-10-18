pub mod archive;
pub mod commands;
pub mod commit;
pub mod decode;
pub mod imaging;
pub mod jobs;
pub mod model;
pub mod presets;
pub mod rules;
pub mod scan;
use tauri::Manager;
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .setup(commands::configure)
        .invoke_handler(tauri::generate_handler![
            commands::choose_source,
            commands::register_dropped_sources,
            commands::list_rules,
            commands::save_rule,
            commands::delete_rule,
            commands::get_current_job,
            commands::get_job_snapshot,
            commands::start_scan,
            commands::get_result_page,
            commands::get_source_issue_page,
            commands::prepare_processing,
            commands::start_processing,
            commands::cancel_job,
            commands::release_job
        ])
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let state = window.state::<commands::SharedState>();
                let job = state
                    .registry
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .job
                    .clone();
                if let Some(job) = job {
                    if !job.snapshot().can_release {
                        api.prevent_close();
                        job.request_cancel();
                        if !state
                            .closing
                            .swap(true, std::sync::atomic::Ordering::Relaxed)
                        {
                            let window = window.clone();
                            tauri::async_runtime::spawn_blocking(move || {
                                while !job.snapshot().can_release {
                                    std::thread::sleep(std::time::Duration::from_millis(100));
                                }
                                let _ = window.destroy();
                            });
                        }
                    }
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("无法启动 ImageTransformer");
}
