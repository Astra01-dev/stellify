pub mod download;
pub mod inspect;
pub mod system;

use std::path::PathBuf;
use tauri::Manager;

/// Dossiers où chercher les binaires : dossier de l'exécutable (sidecars Tauri),
/// dossier de ressources, puis dossier de travail.
pub fn engine_search_dirs(app: &tauri::AppHandle) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            dirs.push(parent.to_path_buf());
        }
    }
    if let Ok(resources) = app.path().resource_dir() {
        dirs.push(resources.clone());
        dirs.push(resources.join("binaries"));
    }
    if let Ok(cwd) = std::env::current_dir() {
        if !dirs.iter().any(|d| d == &cwd) {
            dirs.push(cwd);
        }
    }
    dirs
}
