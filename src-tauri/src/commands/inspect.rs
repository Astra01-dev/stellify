use crate::commands::engine_search_dirs;
use crate::engine::{self, Attempt};
use crate::models::{InspectResult, PlaylistEntry};
use crate::utils::{format_duration_secs, humanize_ytdlp_error, validate_local_cookies_file};
use serde_json::Value;
use tauri::AppHandle;
use tauri_plugin_shell::ShellExt;

/// Ajoute l'authentification et le profil d'extraction a une invocation yt-dlp.
fn apply_auth_and_client_args(
    args: &mut Vec<String>,
    cookies_browser: &str,
    cookies_file_path: &str,
    attempt: &Attempt,
    app: &AppHandle,
) -> Result<(), String> {
    if attempt.use_cookies {
        if let Some(valid_file) = validate_local_cookies_file(cookies_file_path)? {
            args.extend(["--cookies".into(), valid_file]);
        } else if !cookies_browser.trim().is_empty() && cookies_browser != "none" {
            args.extend([
                "--cookies-from-browser".into(),
                cookies_browser.trim().to_string(),
            ]);
        }
    }

    if let Some(extractor_args) = attempt.extractor_args {
        args.extend(["--extractor-args".into(), extractor_args.into()]);
    }

    let search_dirs = engine_search_dirs(app);
    if let Some(runtime) = engine::resolve_js_runtime(&search_dirs) {
        args.extend(runtime.args());
    }
    if let Some(ffmpeg) = engine::resolve_ffmpeg(&search_dirs) {
        args.extend([
            "--ffmpeg-location".into(),
            ffmpeg.to_string_lossy().to_string(),
        ]);
    }

    Ok(())
}

/// Sortie brute de yt-dlp, indépendante du type exposé par le plugin shell.
struct ShellOutput {
    status: tauri_plugin_shell::process::ExitStatus,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

/// Execute yt-dlp avec repli automatique sur un profil d'extraction alternatif.
async fn run_with_fallback(
    app: &AppHandle,
    base_args: Vec<String>,
    url: &str,
    cookies_browser: &str,
    cookies_file_path: &str,
) -> Result<ShellOutput, String> {
    let attempts = engine::attempts_for(url);
    let total = attempts.len();
    let mut best_error: Option<(usize, String)> = None;

    for (index, attempt) in attempts.iter().enumerate() {
        let mut args = base_args.clone();
        apply_auth_and_client_args(
            &mut args,
            cookies_browser,
            cookies_file_path,
            attempt,
            app,
        )?;
        args.push(url.to_string());

        let engine_choice = engine::resolve_engine(&engine_search_dirs(app));
        let command = if engine_choice.is_sidecar() {
            app.shell().sidecar("yt-dlp")
        } else {
            Ok(app.shell().command("yt-dlp"))
        }
        .map_err(|e| humanize_ytdlp_error(&e.to_string()))?;

        let output = command
            .args(args)
            .output()
            .await
            .map_err(|e| humanize_ytdlp_error(&e.to_string()))?;
        let output = ShellOutput {
            status: output.status,
            stdout: output.stdout,
            stderr: output.stderr,
        };

        if output.status.success() {
            return Ok(output);
        }

        let err_str = String::from_utf8_lossy(&output.stderr).to_string();
        let friendly = humanize_ytdlp_error(&err_str);
        let score = engine::error_informative_score(&err_str);
        if best_error
            .as_ref()
            .map(|(best, _)| score > *best)
            .unwrap_or(true)
        {
            best_error = Some((score, friendly));
        }

        if !engine::is_retryable_error(&err_str) || index + 1 == total {
            break;
        }

        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    }

    Err(best_error
        .map(|(_, message)| message)
        .unwrap_or_else(|| "Impossible d'inspecter ce lien.".to_string()))
}

#[tauri::command]
pub async fn inspect_url(
    app: AppHandle,
    url: String,
    cookies_browser: String,
    cookies_file_path: String,
) -> Result<InspectResult, String> {
    let base_args: Vec<String> = vec![
        "--dump-single-json".into(),
        "--flat-playlist".into(),
        "--extractor-retries".into(),
        "2".into(),
    ];

    let output = run_with_fallback(
        &app,
        base_args,
        &url,
        &cookies_browser,
        &cookies_file_path,
    )
    .await?;

    let raw = String::from_utf8_lossy(&output.stdout);
    let json: Value = serde_json::from_str(&raw)
        .map_err(|_| "Impossible de décoder les informations de ce lien.".to_string())?;

    let is_playlist = json.get("_type").and_then(|v| v.as_str()) == Some("playlist")
        || json.get("entries").and_then(|v| v.as_array()).is_some();

    let title = json
        .get("title")
        .and_then(|v| v.as_str())
        .unwrap_or("Média sans titre")
        .to_string();

    let uploader = json
        .get("uploader")
        .or_else(|| json.get("channel"))
        .and_then(|v| v.as_str())
        .unwrap_or("Créateur inconnu")
        .to_string();

    let mut thumbnail = extract_thumbnail(&json);

    let duration = json
        .get("duration_string")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| format_duration_secs(json.get("duration").and_then(|v| v.as_f64())));

    let mut entries: Vec<PlaylistEntry> = Vec::new();
    if is_playlist {
        if let Some(arr) = json.get("entries").and_then(|v| v.as_array()) {
            for (idx, item) in arr.iter().enumerate() {
                let entry_id = item
                    .get("id")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| format!("item-{}", idx + 1));

                let entry_title = item
                    .get("title")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Vidéo sans titre")
                    .to_string();

                let entry_url = item
                    .get("url")
                    .or_else(|| item.get("webpage_url"))
                    .and_then(|v| v.as_str())
                    .map(|s| {
                        if s.starts_with("http") {
                            s.to_string()
                        } else {
                            format!("https://www.youtube.com/watch?v={}", s)
                        }
                    })
                    .unwrap_or_else(|| format!("https://www.youtube.com/watch?v={}", entry_id));

                let entry_dur = item
                    .get("duration_string")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| {
                        format_duration_secs(item.get("duration").and_then(|v| v.as_f64()))
                    });

                let entry_thumb = extract_thumbnail(item);

                entries.push(PlaylistEntry {
                    id: entry_id,
                    title: entry_title,
                    url: entry_url,
                    duration: entry_dur,
                    thumbnail: entry_thumb,
                });
            }
        }
        if thumbnail.is_empty() {
            if let Some(first) = entries.first() {
                thumbnail = first.thumbnail.clone();
            }
        }
    }

    Ok(InspectResult {
        is_playlist,
        title,
        uploader,
        thumbnail,
        duration,
        entries,
    })
}

fn extract_thumbnail(val: &Value) -> String {
    let direct = val
        .get("thumbnail")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    if !direct.is_empty() {
        return direct.to_string();
    }
    if let Some(thumbs) = val.get("thumbnails").and_then(|v| v.as_array()) {
        if let Some(last) = thumbs.last() {
            return last
                .get("url")
                .and_then(|u| u.as_str())
                .unwrap_or("")
                .to_string();
        }
    }
    String::new()
}

#[tauri::command]
pub async fn download_thumbnail_only(
    app: AppHandle,
    url: String,
    output_dir: String,
    cookies_browser: String,
    cookies_file_path: String,
) -> Result<String, String> {
    let output_template = format!("{}/%(title)s (Miniature).%(ext)s", output_dir);
    let base_args: Vec<String> = vec![
        "--no-playlist".into(),
        "--skip-download".into(),
        "--write-thumbnail".into(),
        "--convert-thumbnails".into(),
        "jpg".into(),
        "--windows-filenames".into(),
        "-o".into(),
        output_template,
    ];

    run_with_fallback(
        &app,
        base_args,
        &url,
        &cookies_browser,
        &cookies_file_path,
    )
    .await?;

    Ok("Miniature enregistrée avec succès !".into())
}
