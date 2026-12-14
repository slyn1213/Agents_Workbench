use std::sync::Arc;
pub mod models;
pub mod provider;
pub mod tool_metadata;
mod workbench;
mod workbench_gui;
pub mod providers {
    pub mod dsh;
}
pub fn run() {
    use tauri::Manager;
    use workbench_gui::*;

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            agent_keys,
            change_api_port,
            issue_agent_key,
            revoke_agent_key,
            list_work,
            list_projects,
            review_project_item,
            project_record,
            get_work,
            open_entry,
            open_project_chat,
            source_health,
            refresh_source,
            set_source_scope,
            set_work,
            file_threads,
            set_binding,
            remove_binding,
            new_branch,
            relocate_entry,
            attach_work_file,
            file_review,
            choose_source_directory,
        ])
        .setup(|app| {
            let data_dir = app.path().app_local_data_dir()?;
            #[cfg(debug_assertions)]
            let data_dir = std::env::var_os("AGENTS_WORKBENCH_QA_DATA_DIR")
                .map(std::path::PathBuf::from)
                .filter(|path| path.is_absolute())
                .unwrap_or(data_dir);
            let store = Arc::new(workbench::Workbench::desktop(&data_dir)?);
            app.manage(Arc::clone(&store));
            workbench::intake_api::start(&store);
            for name in workbench::PLATFORMS {
                let store = Arc::clone(&store);
                std::thread::spawn(move || store.monitor(name));
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .unwrap_or_else(|error| {
            log::error!("failed to run workbench: {error}");
            std::process::exit(1);
        });
}
