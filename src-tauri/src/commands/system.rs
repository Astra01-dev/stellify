use crate::process::trigger_system_sleep;
use crate::state::QueueState;
use std::path::Path;
use tauri::{AppHandle, State};
use tauri_plugin_shell::ShellExt;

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

#[tauri::command]
pub async fn update_ytdlp_binary(app: AppHandle) -> Result<String, String> {
    let output = app
        .shell()
        .sidecar("yt-dlp")
        .map_err(|e| e.to_string())?
        .args(["-U"])
        .output()
        .await
        .map_err(|e| format!("Échec de la mise à jour : {}", e))?;

    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();

    if output.status.success() {
        if stdout.is_empty() {
            Ok("Moteur yt-dlp déjà à jour !".into())
        } else {
            Ok(stdout)
        }
    } else {
        Err(if stderr.is_empty() {
            "Impossible de mettre à jour yt-dlp pour le moment.".into()
        } else {
            stderr
        })
    }
}

#[tauri::command]
pub async fn set_max_concurrent(state: State<'_, QueueState>, max: usize) -> Result<(), String> {
    state.limiter.set_max(max);
    Ok(())
}
