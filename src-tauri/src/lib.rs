pub mod ai;
pub mod analysis;
pub mod cache;
pub mod commands;
pub mod error;
pub mod repo;
pub mod settings;
pub mod state;

use state::AppState;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Initialize logging early; ignore errors if already set.
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .try_init();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .setup(|app| {
            let data_dir = app
                .path()
                .app_data_dir()
                .expect("resolve app data dir");
            std::fs::create_dir_all(&data_dir).ok();

            let state = AppState::new(data_dir).expect("init AppState");
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            // settings
            commands::get_settings,
            commands::save_settings,
            commands::test_api_key,
            // repo
            commands::load_from_github,
            commands::load_from_zip,
            commands::load_from_local_dir,
            commands::open_cached_project,
            commands::list_recent_projects,
            commands::delete_project,
            commands::list_file_tree,
            commands::read_file,
            // ai analysis
            commands::run_full_analysis,
            commands::analyze_file,
            commands::chat_new,
            commands::chat_send,
            commands::chat_history,
            // cache lookups
            commands::get_project_summary,
            commands::get_file_summary,
            commands::get_all_file_summaries,
            commands::get_dep_graph,
            commands::get_learning_path,
            // search
            commands::search_query,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
