use crate::commands::engine_search_dirs;
use crate::engine;
use crate::process::trigger_system_sleep;
use crate::state::QueueState;
use std::path::Path;
use std::process::Command;
use tauri::{AppHandle, State};

#[tauri::command]
pub fn put_system_to_sleep() -> Result<(), String> {
    trigger_system_sleep()
}

#[tauri::command]
pub fn open_folder_in_explorer(folder_path: String) -> Result<(), String> {
    let target = if Path::new(&folder_path).exists() {
        folder_path
    } else {
        return Err("Ce dossier n'existe plus sur le disque.".into());
    };

    #[cfg(windows)]
    {
        std::process::Command::new("explorer")
            .arg(&target)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(&target)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open")
            .arg(&target)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Rapport de diagnostic du moteur, affiche dans Réglages.
///
/// Ne contient volontairement aucun cookie, aucune URL et aucun chemin de
/// fichier utilisateur : uniquement les versions et l'origine du binaire.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineReport {
    pub engine_source: String,
    pub ytdlp_version: String,
    pub ffmpeg_version: String,
    pub js_runtime: String,
    pub app_version: String,
    pub platform: String,
}

fn first_non_empty_line(raw: &str) -> Option<String> {
    raw.lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(|line| line.to_string())
}

fn version_of(path: &Path, flag: &str) -> String {
    match Command::new(path).arg(flag).output() {
        Ok(output) => first_non_empty_line(&String::from_utf8_lossy(&output.stdout))
            .or_else(|| first_non_empty_line(&String::from_utf8_lossy(&output.stderr)))
            .unwrap_or_else(|| "inconnue".to_string()),
        Err(err) => format!("indisponible ({err})"),
    }
}

#[tauri::command]
pub fn get_engine_report(app: AppHandle) -> EngineReport {
    let search_dirs = engine_search_dirs(&app);
    let eng = engine::resolve_engine(&search_dirs);

    let ytdlp_version = match &eng.path {
        Some(path) => version_of(path, "--version"),
        None => "introuvable".to_string(),
    };

    let ffmpeg_version = match engine::resolve_ffmpeg(&search_dirs) {
        Some(path) => version_of(&path, "-version"),
        None => "introuvable".to_string(),
    };

    let js_runtime = engine::resolve_js_runtime(&search_dirs)
        .map(|runtime| runtime.describe())
        .unwrap_or_else(|| "absent (Deno ou Node.js recommandé)".to_string());

    EngineReport {
        engine_source: eng.describe(),
        ytdlp_version,
        ffmpeg_version,
        js_runtime,
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        platform: format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
    }
}

#[tauri::command]
pub async fn update_ytdlp_binary(app: AppHandle) -> Result<String, String> {
    let search_dirs = engine_search_dirs(&app);
    let eng = engine::resolve_engine(&search_dirs);
    let path = eng
        .path
        .clone()
        .ok_or_else(|| "Moteur yt-dlp introuvable : réinstallez Stellify ou installez yt-dlp dans le PATH.".to_string())?;

    if !eng.is_sidecar() {
        return Err(
            "Un yt-dlp système a été détecté (winget/scoop). Mettez-le à jour avec votre gestionnaire de paquets : Stellify ne remplace jamais un binaire externe."
                .to_string(),
        );
    }

    if let Some(parent) = path.parent() {
        if !engine::dir_is_writable(parent) {
            return Err(
                "Le dossier du moteur est protégé en écriture (installation système). Réinstallez Stellify dans votre profil utilisateur ou lancez l'application en administrateur pour mettre à jour yt-dlp."
                    .to_string(),
            );
        }
    }

    let before = version_of(&path, "--version");
    let binary = path.clone();
    let output = tauri::async_runtime::spawn_blocking(move || {
        Command::new(&binary).arg("-U").output()
    })
    .await
    .map_err(|e| format!("Échec de la mise à jour : {e}"))?
    .map_err(|e| format!("Échec de la mise à jour : {e}"))?;

    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let after = version_of(&path, "--version");

    if output.status.success() {
        if before == after {
            Ok(format!("Moteur yt-dlp déjà à jour ({after})."))
        } else {
            Ok(format!("Moteur yt-dlp mis à jour : {before} → {after}."))
        }
    } else if !stderr.is_empty() {
        Err(format!("Mise à jour impossible : {stderr}"))
    } else if !stdout.is_empty() {
        Err(format!("Mise à jour impossible : {stdout}"))
    } else {
        Err("Impossible de mettre à jour yt-dlp pour le moment.".into())
    }
}

#[tauri::command]
pub async fn set_max_concurrent(state: State<'_, QueueState>, max: usize) -> Result<(), String> {
    state.limiter.set_max(max);
    Ok(())
}
