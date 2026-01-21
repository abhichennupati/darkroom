pub mod config;
pub mod import;
pub mod metadata;

use config::Config;
use import::{bulk_import_photos, ImportRegistry, ImportResult, BulkImportResult};
use std::fs;
use std::path::Path;

// Learn more about Tauri commands at https://tauri.app/develop/calling-rust/
#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {}! You've been greeted from Rust!", name)
}

#[derive(serde::Serialize)]
pub struct InitializeResult {
    pub created: bool,
    pub message: String,
}

#[tauri::command]
fn initialize(path: &str) -> Result<InitializeResult, String> {
    let working_dir = Path::new(path);

    // Check if config already exists (working directory is already initialized)
    if Config::exists(working_dir) {
        return Ok(InitializeResult {
            created: false,
            message: "Working directory already initialized".to_string(),
        });
    }

    // Create the working directory if it doesn't exist
    if !working_dir.exists() {
        fs::create_dir_all(working_dir)
            .map_err(|e| format!("Failed to create working directory: {}", e))?;
    }

    // Create the date-based folder structure base directories
    // Photos will be organized as: working_dir/YYYY/MM/
    // We don't pre-create year/month folders - they'll be created during import

    // Create and save the config file
    let config = Config::new();
    config.save(working_dir)?;

    Ok(InitializeResult {
        created: true,
        message: format!("Initialized working directory at {}", path),
    })
}

#[tauri::command]
fn import_single_photo(source_path: &str, working_dir: &str) -> Result<ImportResult, String> {
    let source = Path::new(source_path);
    let working = Path::new(working_dir);

    // Load the registry
    let mut registry = ImportRegistry::load(working)?;

    // Import the photo
    let result = import::import_photo(source, working, &mut registry)?;

    // Save the registry if import was successful
    if result.success {
        registry.save(working)?;
    }

    Ok(result)
}

#[tauri::command]
fn import_photos_from_directory(source_dir: &str, working_dir: &str) -> Result<BulkImportResult, String> {
    let source = Path::new(source_dir);
    let working = Path::new(working_dir);

    bulk_import_photos(source, working)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_store::Builder::default().build())
        .invoke_handler(tauri::generate_handler![greet, initialize, import_single_photo, import_photos_from_directory])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
