mod commands;

use commands::AppState;
use pharos_engine::{Engine, KeyringStore};
use tauri::Manager;
use tauri_specta::{Builder, collect_commands};

pub const BINDINGS_PATH: &str = "../app/src/bindings.ts";

#[tauri::command]
#[specta::specta]
fn ping() -> String {
    "pong".into()
}

/// Single source of truth for the IPC surface. Bindings are generated from this.
pub fn specta_builder() -> Builder<tauri::Wry> {
    Builder::<tauri::Wry>::new()
        .disable_serde_phases()
        .commands(collect_commands![
            ping,
            commands::git_version,
            commands::get_source,
            commands::add_source,
            commands::bundled_platform,
            commands::connect_bundled,
            commands::plan_sync,
            commands::list_entities,
            commands::get_entity,
            commands::open_entity_link,
            commands::entity_sections,
            commands::run_entity_section,
            commands::save_section_choices,
            commands::set_section_choice,
            commands::mark_sections_seen,
            commands::my_team,
            commands::pending_sync,
            commands::apply_sync,
            commands::approve_widget,
            commands::report_widget,
            commands::discard_sync,
            commands::list_widgets,
            commands::list_dashboards,
            commands::get_platform,
            commands::get_settings,
            commands::set_input,
            commands::set_secret,
            commands::remove_secret,
            commands::remove_stored,
            commands::get_search_path,
            commands::set_search_path,
            commands::disconnect,
            commands::run_placement,
            commands::list_catalog,
            commands::create_dashboard,
            commands::rename_dashboard,
            commands::delete_dashboard,
            commands::add_widget,
            commands::create_group,
            commands::rename_placement,
            commands::set_placement_inputs,
            commands::set_layout,
            commands::duplicate_dashboard,
            commands::remove_widget,
            commands::set_landing,
        ])
}

pub fn export_bindings(builder: &Builder<tauri::Wry>, path: &str) {
    builder
        .export(specta_typescript::Typescript::default(), path)
        .expect("failed to export typescript bindings");
}

pub fn run() {
    let builder = specta_builder();

    #[cfg(debug_assertions)]
    export_bindings(&builder, BINDINGS_PATH);

    tauri::Builder::default()
        // The opener is used from Rust only (design anti-goal: no frontend-triggered opens;
        // D-026 links stay text), so the click-intercepting script is disabled.
        .plugin(
            tauri_plugin_opener::Builder::new()
                .open_js_links_on_click(false)
                .build(),
        )
        .invoke_handler(builder.invoke_handler())
        .setup(move |app| {
            builder.mount_events(app);
            // Secrets follow the app identifier, so a branded build never shares them (T-013).
            let keyring = KeyringStore::new(app.config().identifier.clone());
            let engine = Engine::open_with(&app.path().app_data_dir()?, Box::new(keyring))?;
            app.manage(AppState::new(engine));
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ping_returns_pong() {
        assert_eq!(ping(), "pong");
    }

    #[test]
    fn frontend_capabilities_cannot_open_urls() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("capabilities");
        let mut checked = 0;
        for entry in std::fs::read_dir(&dir).expect("capabilities dir") {
            let path = entry.expect("dir entry").path();
            let text = std::fs::read_to_string(&path).expect("read capability");
            assert!(!text.contains("opener"), "{} grants opener", path.display());
            checked += 1;
        }
        assert!(checked > 0, "no capability files found");
    }

    /// Plain Pharos keeps reading the secrets it stored before keyrings followed the identifier.
    #[test]
    fn default_identifier_is_the_legacy_keyring_service() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tauri.conf.json");
        let conf: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(path).expect("read conf")).expect("json");
        assert_eq!(conf["identifier"], pharos_engine::KEYRING_SERVICE);
    }

    /// Regenerates bindings; CI fails if the committed file drifts (`git diff --exit-code`).
    #[test]
    fn export_bindings_up_to_date() {
        export_bindings(&specta_builder(), BINDINGS_PATH);
    }
}
