use crate::config::Config;
use crate::metadata::extract_metadata;
use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};

const REGISTRY_FILENAME: &str = ".photo_registry.json";
const SUPPORTED_EXTENSIONS: &[&str] = &["jpg", "jpeg", "png", "heic", "heif", "rw2", "dng", "cr2", "nef", "arw"];

#[derive(Debug, Serialize, Deserialize, Default)]
pub struct ImportRegistry {
    pub imported_hashes: HashSet<String>,
}

impl ImportRegistry {
    pub fn registry_path(working_dir: &Path) -> PathBuf {
        working_dir.join(REGISTRY_FILENAME)
    }

    pub fn load(working_dir: &Path) -> Result<Self, String> {
        let path = Self::registry_path(working_dir);
        if !path.exists() {
            return Ok(Self::default());
        }
        let contents = fs::read_to_string(&path)
            .map_err(|e| format!("Failed to read registry: {}", e))?;
        serde_json::from_str(&contents)
            .map_err(|e| format!("Failed to parse registry: {}", e))
    }

    pub fn save(&self, working_dir: &Path) -> Result<(), String> {
        let path = Self::registry_path(working_dir);
        let contents = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Failed to serialize registry: {}", e))?;
        fs::write(&path, contents)
            .map_err(|e| format!("Failed to write registry: {}", e))
    }

    pub fn contains(&self, hash: &str) -> bool {
        self.imported_hashes.contains(hash)
    }

    pub fn insert(&mut self, hash: String) {
        self.imported_hashes.insert(hash);
    }
}

#[derive(Debug, Serialize)]
pub struct ImportResult {
    pub success: bool,
    pub message: String,
    pub destination: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct BulkImportResult {
    pub total_found: usize,
    pub imported: usize,
    pub skipped_duplicates: usize,
    pub failed: usize,
    pub errors: Vec<String>,
}

/// Calculate SHA-256 hash of a file
fn calculate_file_hash(path: &Path) -> Result<String, String> {
    let file = File::open(path)
        .map_err(|e| format!("Failed to open file for hashing: {}", e))?;
    let mut reader = BufReader::new(file);
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 8192];

    loop {
        let bytes_read = reader.read(&mut buffer)
            .map_err(|e| format!("Failed to read file for hashing: {}", e))?;
        if bytes_read == 0 {
            break;
        }
        hasher.update(&buffer[..bytes_read]);
    }

    Ok(format!("{:x}", hasher.finalize()))
}

/// Generate the destination path based on the photo's date
fn generate_destination_path(
    working_dir: &Path,
    original_path: &Path,
    date: Option<NaiveDateTime>,
) -> PathBuf {
    let filename = original_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("unknown");

    let (year, month) = match date {
        Some(dt) => (dt.format("%Y").to_string(), dt.format("%m").to_string()),
        None => ("undated".to_string(), "unknown".to_string()),
    };

    working_dir.join(&year).join(&month).join(filename)
}

/// Check if a file has a supported image extension
fn is_supported_image(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| SUPPORTED_EXTENSIONS.contains(&ext.to_lowercase().as_str()))
        .unwrap_or(false)
}

/// Import a single photo into the working directory
pub fn import_photo(
    source_path: &Path,
    working_dir: &Path,
    registry: &mut ImportRegistry,
) -> Result<ImportResult, String> {
    // Verify source file exists
    if !source_path.exists() {
        return Err(format!("Source file does not exist: {:?}", source_path));
    }

    // Check if it's a supported image type
    if !is_supported_image(source_path) {
        return Ok(ImportResult {
            success: false,
            message: "Unsupported file type".to_string(),
            destination: None,
        });
    }

    // Calculate file hash for duplicate detection
    let hash = calculate_file_hash(source_path)?;

    // Check if already imported
    if registry.contains(&hash) {
        return Ok(ImportResult {
            success: false,
            message: "File already imported (duplicate detected)".to_string(),
            destination: None,
        });
    }

    // Extract metadata to get the date
    let metadata = extract_metadata(source_path)?;

    // Generate destination path based on date
    let dest_path = generate_destination_path(working_dir, source_path, metadata.date);

    // Handle filename conflicts
    let final_dest = resolve_filename_conflict(&dest_path);

    // Create parent directories if needed
    if let Some(parent) = final_dest.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create directory: {}", e))?;
    }

    // Copy the file
    fs::copy(source_path, &final_dest)
        .map_err(|e| format!("Failed to copy file: {}", e))?;

    // Add to registry
    registry.insert(hash);

    Ok(ImportResult {
        success: true,
        message: "Photo imported successfully".to_string(),
        destination: Some(final_dest.to_string_lossy().to_string()),
    })
}

/// Resolve filename conflicts by appending a number
fn resolve_filename_conflict(path: &Path) -> PathBuf {
    if !path.exists() {
        return path.to_path_buf();
    }

    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("file");
    let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    let parent = path.parent().unwrap_or(Path::new("."));

    let mut counter = 1;
    loop {
        let new_name = if extension.is_empty() {
            format!("{}_{}", stem, counter)
        } else {
            format!("{}_{}.{}", stem, counter, extension)
        };
        let new_path = parent.join(&new_name);
        if !new_path.exists() {
            return new_path;
        }
        counter += 1;
    }
}

/// Recursively find all image files in a directory
fn find_images_recursive(dir: &Path) -> Vec<PathBuf> {
    let mut images = Vec::new();

    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                images.extend(find_images_recursive(&path));
            } else if is_supported_image(&path) {
                images.push(path);
            }
        }
    }

    images
}

/// Import all photos from a directory (recursively)
pub fn bulk_import_photos(
    source_dir: &Path,
    working_dir: &Path,
) -> Result<BulkImportResult, String> {
    // Verify source directory exists
    if !source_dir.exists() || !source_dir.is_dir() {
        return Err(format!("Source directory does not exist: {:?}", source_dir));
    }

    // Load config to ensure working directory is initialized
    if !Config::exists(working_dir) {
        return Err("Working directory not initialized. Call initialize() first.".to_string());
    }

    // Load the import registry
    let mut registry = ImportRegistry::load(working_dir)?;

    // Find all images
    let images = find_images_recursive(source_dir);
    let total_found = images.len();

    let mut imported = 0;
    let mut skipped_duplicates = 0;
    let mut failed = 0;
    let mut errors = Vec::new();

    // Import each image
    for image_path in images {
        match import_photo(&image_path, working_dir, &mut registry) {
            Ok(result) => {
                if result.success {
                    imported += 1;
                } else if result.message.contains("duplicate") {
                    skipped_duplicates += 1;
                } else {
                    failed += 1;
                    errors.push(format!("{:?}: {}", image_path, result.message));
                }
            }
            Err(e) => {
                failed += 1;
                errors.push(format!("{:?}: {}", image_path, e));
            }
        }
    }

    // Save the updated registry
    registry.save(working_dir)?;

    Ok(BulkImportResult {
        total_found,
        imported,
        skipped_duplicates,
        failed,
        errors,
    })
}
