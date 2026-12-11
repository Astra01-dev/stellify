use crate::commands::engine_search_dirs;
use crate::engine::{self, Attempt, JsRuntime};
use crate::models::{DownloadRequest, TaskUpdatePayload};
use crate::process::suspend_or_resume_process;
use crate::state::{ActiveTask, QueueState};
use crate::utils::{
    cleanup_partial_files, humanize_ytdlp_error, is_ffmpeg_merge_failure, is_ffmpeg_missing,
    resolve_target_dir, validate_local_cookies_file,
};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_shell::process::CommandEvent;
use tauri_plugin_shell::ShellExt;

/// Outils annexes resolus une fois par telechargement.
struct Toolchain {
    js_runtime: Option<JsRuntime>,
    ffmpeg: Option<PathBuf>,
}

impl Toolchain {
    fn resolve(app: &AppHandle) -> Self {
        let search_dirs = tool_search_dirs(app);
        Self {
            js_runtime: engine::resolve_js_runtime(&search_dirs),
            ffmpeg: engine::resolve_ffmpeg(&search_dirs),
        }
    }
}

/// Dossiers où chercher les binaires (voir `commands::engine_search_dirs`).
fn tool_search_dirs(app: &AppHandle) -> Vec<PathBuf> {
    engine_search_dirs(app)
}

#[allow(clippy::too_many_arguments)]
fn emit_update(
    app: &AppHandle,
    id: &str,
    status: &str,
    percent: f64,
    speed: &str,
    eta: &str,
    error_message: Option<String>,
    file_path: Option<String>,
) {
    let _ = app.emit(
        "task-update",
        TaskUpdatePayload {
            id: id.to_string(),
            status: status.to_string(),
            percent,
            speed: speed.to_string(),
            eta: eta.to_string(),
            error_message,
            file_path,
        },
    );
}

/// Tri des formats aligne sur le conteneur : un MP4 ne doit pas preferer
/// VP9/Opus (mauvais pour la compatibilite et certains builds FFmpeg), et un
/// WebM ne doit pas preferer H.264/AAC (non supportes par le conteneur).
fn video_sort_spec(codec_pref: &str, container: &str) -> Option<&'static str> {
    match (codec_pref, container) {
        ("modern", "mp4") => Some("vcodec:av01:h264,res,acodec:m4a"),
        ("modern", "webm") => Some("vcodec:vp9:av01,res,acodec:opus"),
        ("modern", "mkv") => Some("vcodec:av01:vp9:h264,res,acodec:opus:m4a"),
        ("compat", "webm") => Some("vcodec:vp9:av01,res,acodec:opus"),
        ("compat", _) => Some("vcodec:h264,res,acodec:m4a"),
        _ => None,
    }
}

fn output_template(req: &DownloadRequest, final_dir: &str) -> String {
    let quality_tag = match req.quality.as_str() {
        "best" => "Auto".to_string(),
        "worst" => "Eco".to_string(),
        "audio" => req.audio_format.to_uppercase(),
        other => format!("{}p", other),
    };

    let base_tpl = if req.filename_template.trim().is_empty() {
        "%(title)s (%(quality)s)".to_string()
    } else {
        req.filename_template.trim().to_string()
    };
    let resolved_tpl = base_tpl.replace("%(quality)s", &quality_tag);
    format!("{}/{}.%(ext)s", final_dir, resolved_tpl)
}

/// Arguments communs a toutes les tentatives (sortie, reprise, cookies...).
fn push_common_args(
    args: &mut Vec<String>,
    req: &DownloadRequest,
    final_dir: &str,
    cache_str: &str,
    valid_cookies_file: Option<String>,
    attempt: &Attempt,
    tools: &Toolchain,
) {
    args.extend([
        "-o".into(),
        output_template(req, final_dir),
        "--no-playlist".into(),
        "--continue".into(),
        "--extractor-retries".into(),
        "2".into(),
        "--retries".into(),
        "5".into(),
        "--fragment-retries".into(),
        "5".into(),
        "--concurrent-fragments".into(),
        "4".into(),
        "--cache-dir".into(),
        cache_str.to_string(),
        "--windows-filenames".into(),
        "--newline".into(),
        "--print".into(),
        "after_move:FINALPATH:%(filepath)s".into(),
        "--progress-template".into(),
        "PROGRESS:%(progress._percent_str)s|%(progress._speed_str)s|%(progress._eta_str)s".into(),
    ]);

    // Runtime JavaScript : indispensable a l'extracteur YouTube moderne.
    if let Some(runtime) = &tools.js_runtime {
        args.extend(runtime.args());
    }

    // FFmpeg explicite : le merge et la post-conversion restent fiables meme
    // quand on retombe sur un binaire yt-dlp hors du dossier de l'application.
    if let Some(ffmpeg) = &tools.ffmpeg {
        args.extend([
            "--ffmpeg-location".into(),
            ffmpeg.to_string_lossy().to_string(),
        ]);
    }

    if attempt.use_cookies {
        if let Some(cfile) = valid_cookies_file {
            args.extend(["--cookies".into(), cfile]);
        } else if !req.cookies_browser.trim().is_empty() && req.cookies_browser != "none" {
            args.extend(["--cookies-from-browser".into(), req.cookies_browser.clone()]);
        }
    }

    if let Some(extractor_args) = attempt.extractor_args {
        args.extend(["--extractor-args".into(), extractor_args.into()]);
    }

    if !req.rate_limit.trim().is_empty() {
        args.extend(["--limit-rate".into(), req.rate_limit.trim().to_string()]);
    }
}

fn build_ytdlp_args(
    req: &DownloadRequest,
    final_dir: &str,
    cache_str: &str,
    valid_cookies_file: Option<String>,
    attempt: &Attempt,
    tools: &Toolchain,
    container_override: Option<&str>,
) -> Vec<String> {
    let format_arg = match req.quality.as_str() {
        "audio" => "bestaudio/best".to_string(),
        "worst" => "worstvideo+worstaudio/worst".to_string(),
        "best" => "bv*+ba/b".to_string(),
        q => format!("bv*[height<={q}]+ba/b[height<={q}]/bv*+ba/b"),
    };

    let mut args: Vec<String> = vec!["-f".into(), format_arg];
    push_common_args(
        &mut args,
        req,
        final_dir,
        cache_str,
        valid_cookies_file,
        attempt,
        tools,
    );

    args.push("--embed-metadata".into());

    if req.quality != "audio" {
        let container = container_override
            .filter(|c| ["mp4", "mkv", "webm"].contains(c))
            .map(str::to_string)
            .unwrap_or_else(|| {
                if ["mp4", "mkv", "webm"].contains(&req.container.as_str()) {
                    req.container.clone()
                } else {
                    "mp4".into()
                }
            });

        if let Some(sort) = video_sort_spec(&req.codec_pref, &container) {
            args.extend(["-S".into(), sort.into()]);
        }

        args.extend(["--merge-output-format".into(), container]);

        if req.embed_subtitles {
            let lang = if req.subtitle_lang == "en" {
                "en,en.*"
            } else {
                "fr,fr.*"
            };
            args.extend([
                "--write-subs".into(),
                "--sub-langs".into(),
                lang.into(),
                "--embed-subs".into(),
            ]);
        }
    } else {
        let afmt = if ["mp3", "m4a", "flac", "wav", "opus"].contains(&req.audio_format.as_str()) {
            req.audio_format.clone()
        } else {
            "mp3".into()
        };
        let abitrate = if ["128K", "192K", "320K"].contains(&req.audio_bitrate.as_str()) {
            req.audio_bitrate.clone()
        } else {
            "192K".into()
        };
        args.extend([
            "-x".into(),
            "--audio-format".into(),
            afmt,
            "--audio-quality".into(),
            abitrate,
        ]);
    }

    if req.sponsorblock {
        args.extend([
            "--sponsorblock-remove".into(),
            "sponsor,intro,outro,selfpromo".into(),
        ]);
    }

    if req.embed_chapters {
        args.push("--embed-chapters".into());
    }
    if req.split_chapters {
        args.push("--split-chapters".into());
    }

    let start = req.clip_start.trim();
    let end = req.clip_end.trim();
    if !start.is_empty() || !end.is_empty() {
        let s = if start.is_empty() { "00:00" } else { start };
        let e = if end.is_empty() { "inf" } else { end };
        args.extend([
            "--download-sections".into(),
            format!("*{}-{}", s, e),
            "--force-keyframes-at-cuts".into(),
        ]);
    }

    if !req.rate_limit.trim().is_empty() {
        args.extend(["--limit-rate".into(), req.rate_limit.trim().to_string()]);
    }

    args.push(req.url.clone());
    args
}

/// Dernier recours quand FFmpeg est absent/bloque ou que l'assemblage echoue
/// malgre le repli MKV : on recupere un fichier deja muxe, sans aucun
/// post-traitement (ni fusion, ni sous-titres, ni metadonnees, ni decoupe).
fn build_basic_args(
    req: &DownloadRequest,
    final_dir: &str,
    cache_str: &str,
    valid_cookies_file: Option<String>,
    attempt: &Attempt,
    tools: &Toolchain,
) -> Vec<String> {
    let format_arg = if req.quality == "audio" {
        "bestaudio[ext=m4a]/bestaudio/best"
    } else {
        "best[ext=mp4]/best[ext=webm]/best"
    };

    let mut args: Vec<String> = vec!["-f".into(), format_arg.to_string()];
    push_common_args(
        &mut args,
        req,
        final_dir,
        cache_str,
        valid_cookies_file,
        attempt,
        tools,
    );
    args.push(req.url.clone());
    args
}

enum AttemptResult {
    Completed(Option<String>),
    Cancelled,
    Failed {
        friendly: String,
        raw: String,
        retryable: bool,
    },
    SpawnFailed(String),
}

/// Vrai si la tache doit s'arreter (annulee ou retiree de la file).
async fn task_should_stop(state: &QueueState, id: &str) -> bool {
    let tasks = state.tasks.lock().await;
    match tasks.get(id) {
        Some(task) => task.cancelled,
        None => true,
    }
}

/// Execute une tentative yt-dlp complete et suit ses evenements.
async fn run_attempt(
    app: &AppHandle,
    state: &QueueState,
    req: &DownloadRequest,
    eng: &engine::Engine,
    args: Vec<String>,
) -> AttemptResult {
    let command = if eng.is_sidecar() {
        app.shell().sidecar("yt-dlp")
    } else {
        Ok(app.shell().command("yt-dlp"))
    };

    let command = match command {
        Ok(cmd) => cmd.args(args),
        Err(err) => return AttemptResult::SpawnFailed(err.to_string()),
    };

    let (mut rx, child) = match command.spawn() {
        Ok(pair) => pair,
        Err(err) => return AttemptResult::SpawnFailed(err.to_string()),
    };
    let pid = child.pid();

    {
        let mut tasks = state.tasks.lock().await;
        match tasks.get_mut(&req.id) {
            Some(task) => {
                if task.cancelled {
                    let _ = child.kill();
                    return AttemptResult::Cancelled;
                }
                task.child = Some(child);
                task.pid = pid;
            }
            None => {
                let _ = child.kill();
                return AttemptResult::Cancelled;
            }
        }
    }

    emit_update(
        app,
        &req.id,
        "downloading",
        0.0,
        "Connexion...",
        "-",
        None,
        None,
    );

    let mut stderr_buffer = String::new();
    let mut final_file_path: Option<String> = None;

    while let Some(event) = rx.recv().await {
        match event {
            CommandEvent::Stdout(line_bytes) => {
                let line = String::from_utf8_lossy(&line_bytes);
                if let Some(fpath) = line.strip_prefix("FINALPATH:") {
                    final_file_path = Some(fpath.trim().to_string());
                } else if let Some(data) = line.strip_prefix("PROGRESS:") {
                    let parts: Vec<&str> = data.trim().split('|').collect();
                    if parts.len() == 3 {
                        let percent_str = parts[0].trim().trim_end_matches('%');
                        let percent = percent_str.parse::<f64>().unwrap_or(0.0);

                        let is_paused = {
                            let tasks = state.tasks.lock().await;
                            tasks.get(&req.id).map(|t| t.paused).unwrap_or(false)
                        };

                        if !is_paused {
                            emit_update(
                                app,
                                &req.id,
                                "downloading",
                                percent,
                                parts[1].trim(),
                                parts[2].trim(),
                                None,
                                None,
                            );
                        }
                    }
                } else if line.contains("[Merger]")
                    || line.contains("[ExtractAudio]")
                    || line.contains("[EmbedSubtitle]")
                    || line.contains("[EmbedThumbnail]")
                    || line.contains("[SplitChapters]")
                {
                    emit_update(app, &req.id, "processing", 100.0, "-", "00:00", None, None);
                }
            }
            CommandEvent::Stderr(err_bytes) => {
                stderr_buffer.push_str(&String::from_utf8_lossy(&err_bytes));
            }
            CommandEvent::Terminated(payload) => {
                let was_cancelled = {
                    let mut tasks = state.tasks.lock().await;
                    match tasks.get_mut(&req.id) {
                        Some(task) => {
                            task.child = None;
                            task.pid = 0;
                            task.cancelled
                        }
                        None => true,
                    }
                };

                if was_cancelled {
                    return AttemptResult::Cancelled;
                }

                if payload.code == Some(0) {
                    return AttemptResult::Completed(final_file_path);
                }

                return AttemptResult::Failed {
                    friendly: humanize_ytdlp_error(&stderr_buffer),
                    retryable: engine::is_retryable_error(&stderr_buffer),
                    raw: stderr_buffer,
                };
            }
            _ => {}
        }
    }

    AttemptResult::Failed {
        friendly: humanize_ytdlp_error(&stderr_buffer),
        retryable: false,
        raw: stderr_buffer,
    }
}

#[tauri::command]
pub async fn enqueue_download(
    app: AppHandle,
    state: State<'_, QueueState>,
    req: DownloadRequest,
) -> Result<(), String> {
    let valid_cookies_file = match validate_local_cookies_file(&req.cookies_file_path) {
        Ok(f) => f,
        Err(msg) => {
            let full_msg = format!("[ACTION:SETTINGS] {}", msg);
            emit_update(
                &app,
                &req.id,
                "error",
                0.0,
                "-",
                "-",
                Some(full_msg.clone()),
                None,
            );
            return Err(full_msg);
        }
    };

    let final_dir = resolve_target_dir(&req.output_dir, &req.playlist_subfolder);

    // Le dossier choisi peut avoir ete supprime/deplace entre deux sessions :
    // on le recree au lieu de laisser yt-dlp echouer a l'ecriture.
    if let Err(err) = std::fs::create_dir_all(&final_dir) {
        let message = format!(
            "[ACTION:SETTINGS] Impossible de préparer le dossier de destination « {} » : {}. \
             Choisissez un dossier accessible dans les réglages, puis réessayez.",
            final_dir, err
        );
        emit_update(
            &app,
            &req.id,
            "error",
            0.0,
            "-",
            "-",
            Some(message.clone()),
            None,
        );
        return Err(message);
    }

    {
        let mut tasks = state.tasks.lock().await;
        tasks.insert(
            req.id.clone(),
            ActiveTask {
                child: None,
                pid: 0,
                paused: false,
                cancelled: false,
                target_dir: final_dir.clone(),
            },
        );
    }

    emit_update(
        &app,
        &req.id,
        "queued",
        0.0,
        "En attente...",
        "-",
        None,
        None,
    );

    let _permit = state.limiter.acquire().await;

    if task_should_stop(&state, &req.id).await {
        state.tasks.lock().await.remove(&req.id);
        return Ok(());
    }

    let cache_dir = app
        .path()
        .app_cache_dir()
        .unwrap_or_else(|_| Path::new(&final_dir).to_path_buf());
    let _ = std::fs::create_dir_all(&cache_dir);
    let cache_str = cache_dir.to_string_lossy().to_string();

    let engine_choice = engine::resolve_engine(&tool_search_dirs(&app));
    let tools = Toolchain::resolve(&app);

    let is_youtube = engine::is_youtube_url(&req.url);
    if is_youtube && tools.js_runtime.is_none() {
        eprintln!(
            "[stellify] Aucun runtime JavaScript détecté (deno/node) : \
             la compatibilité YouTube est réduite et certains formats peuvent manquer."
        );
        emit_update(
            &app,
            &req.id,
            "downloading",
            0.0,
            "Compatibilité YouTube réduite : installez Deno ou Node.js",
            "-",
            None,
            None,
        );
    }

    let attempts = engine::attempts_for(&req.url);
    let total = attempts.len();
    let mut best_error: Option<(usize, String, String)> = None;
    let mut ffmpeg_fallback_hint = false;

    for (index, attempt) in attempts.iter().enumerate() {
        if task_should_stop(&state, &req.id).await {
            state.tasks.lock().await.remove(&req.id);
            cleanup_partial_files(&final_dir);
            emit_update(&app, &req.id, "cancelled", 0.0, "-", "-", None, None);
            return Ok(());
        }

        if index > 0 {
            emit_update(
                &app,
                &req.id,
                "downloading",
                0.0,
                &format!("Nouvelle tentative ({})...", attempt.label),
                "-",
                None,
                None,
            );
            // Petit délai pour laisser YouTube retomber avant de changer de client.
            tokio::time::sleep(std::time::Duration::from_millis(700)).await;
        }

        let cookies = if attempt.use_cookies {
            valid_cookies_file.clone()
        } else {
            None
        };

        let args = build_ytdlp_args(&req, &final_dir, &cache_str, cookies, attempt, &tools, None);

        let result = run_attempt(&app, &state, &req, &engine_choice, args).await;

        match result {
            AttemptResult::Completed(file_path) => {
                state.tasks.lock().await.remove(&req.id);
                emit_update(
                    &app,
                    &req.id,
                    "completed",
                    100.0,
                    "-",
                    "00:00",
                    None,
                    file_path,
                );
                return Ok(());
            }
            AttemptResult::Cancelled => {
                state.tasks.lock().await.remove(&req.id);
                cleanup_partial_files(&final_dir);
                emit_update(&app, &req.id, "cancelled", 0.0, "-", "-", None, None);
                return Ok(());
            }
            AttemptResult::SpawnFailed(err) => {
                let friendly = humanize_ytdlp_error(&err);
                let score = engine::error_informative_score(&err);
                best_error = keep_better_error(best_error, score, friendly, err);
                // Panne du binaire (introuvable, verrouillé...) : changer de
                // client YouTube ne résoudra rien, on s'arrête tout de suite.
                break;
            }
            AttemptResult::Failed {
                friendly,
                raw,
                retryable,
            } => {
                ffmpeg_fallback_hint = ffmpeg_fallback_hint
                    || is_ffmpeg_missing(&raw)
                    || is_ffmpeg_merge_failure(&raw);
                let score = engine::error_informative_score(&raw);
                best_error = keep_better_error(best_error, score, friendly, raw);
                if !retryable || index + 1 == total {
                    break;
                }
            }
        }
    }

    // Repli automatique : certains couples vidéo/audio ne peuvent pas être
    // assemblés dans le conteneur demandé (ex. H.264 + Opus dans WebM, ou
    // VP9/Opus dans MP4 selon le build FFmpeg). MKV accepte tous les codecs,
    // et les formats déjà téléchargés sont réutilisés grâce à --continue.
    let needs_mkv_fallback = req.quality != "audio"
        && req.container != "mkv"
        && best_error
            .as_ref()
            .map(|(_, _, raw)| is_ffmpeg_merge_failure(raw))
            .unwrap_or(false);

    if needs_mkv_fallback {
        emit_update(
            &app,
            &req.id,
            "downloading",
            0.0,
            "Assemblage alternatif (MKV)...",
            "-",
            None,
            None,
        );

        let fallback_attempt = &attempts[0];
        let cookies = if fallback_attempt.use_cookies {
            valid_cookies_file.clone()
        } else {
            None
        };
        let args = build_ytdlp_args(
            &req,
            &final_dir,
            &cache_str,
            cookies,
            fallback_attempt,
            &tools,
            Some("mkv"),
        );

        match run_attempt(&app, &state, &req, &engine_choice, args).await {
            AttemptResult::Completed(file_path) => {
                state.tasks.lock().await.remove(&req.id);
                emit_update(
                    &app,
                    &req.id,
                    "completed",
                    100.0,
                    "-",
                    "00:00",
                    None,
                    file_path,
                );
                return Ok(());
            }
            AttemptResult::Cancelled => {
                state.tasks.lock().await.remove(&req.id);
                cleanup_partial_files(&final_dir);
                emit_update(&app, &req.id, "cancelled", 0.0, "-", "-", None, None);
                return Ok(());
            }
            AttemptResult::Failed { friendly, raw, .. } => {
                ffmpeg_fallback_hint = ffmpeg_fallback_hint
                    || is_ffmpeg_missing(&raw)
                    || is_ffmpeg_merge_failure(&raw);
                let score = engine::error_informative_score(&raw);
                best_error = keep_better_error(best_error, score, friendly, raw);
            }
            AttemptResult::SpawnFailed(err) => {
                let friendly = humanize_ytdlp_error(&err);
                let score = engine::error_informative_score(&err);
                best_error = keep_better_error(best_error, score, friendly, err);
            }
        }
    }

    // Dernier recours : FFmpeg absent/bloque, ou assemblage impossible meme en
    // MKV. On recupere un fichier deja muxe (ou l'audio d'origine) sans aucun
    // post-traitement, pour ne pas laisser l'utilisateur sans fichier.
    let needs_basic_fallback = ffmpeg_fallback_hint;

    if needs_basic_fallback {
        emit_update(
            &app,
            &req.id,
            "downloading",
            0.0,
            "Téléchargement simplifié (sans assemblage)...",
            "-",
            None,
            None,
        );

        let basic_attempt = &attempts[0];
        let cookies = if basic_attempt.use_cookies {
            valid_cookies_file.clone()
        } else {
            None
        };
        let args = build_basic_args(&req, &final_dir, &cache_str, cookies, basic_attempt, &tools);

        match run_attempt(&app, &state, &req, &engine_choice, args).await {
            AttemptResult::Completed(file_path) => {
                state.tasks.lock().await.remove(&req.id);
                emit_update(
                    &app,
                    &req.id,
                    "completed",
                    100.0,
                    "-",
                    "00:00",
                    None,
                    file_path,
                );
                return Ok(());
            }
            AttemptResult::Cancelled => {
                state.tasks.lock().await.remove(&req.id);
                cleanup_partial_files(&final_dir);
                emit_update(&app, &req.id, "cancelled", 0.0, "-", "-", None, None);
                return Ok(());
            }
            AttemptResult::Failed { friendly, raw, .. } => {
                let score = engine::error_informative_score(&raw);
                best_error = keep_better_error(best_error, score, friendly, raw);
            }
            AttemptResult::SpawnFailed(err) => {
                let friendly = humanize_ytdlp_error(&err);
                let score = engine::error_informative_score(&err);
                best_error = keep_better_error(best_error, score, friendly, err);
            }
        }
    }

    if task_should_stop(&state, &req.id).await {
        state.tasks.lock().await.remove(&req.id);
        cleanup_partial_files(&final_dir);
        emit_update(&app, &req.id, "cancelled", 0.0, "-", "-", None, None);
        return Ok(());
    }

    let friendly = best_error
        .map(|(_, message, _)| message)
        .unwrap_or_else(|| "Échec yt-dlp : erreur inconnue.".to_string());

    state.tasks.lock().await.remove(&req.id);
    emit_update(
        &app,
        &req.id,
        "error",
        0.0,
        "-",
        "-",
        Some(friendly.clone()),
        None,
    );
    Err(friendly)
}

fn keep_better_error(
    current: Option<(usize, String, String)>,
    score: usize,
    message: String,
    raw: String,
) -> Option<(usize, String, String)> {
    match current {
        Some((best_score, best_message, best_raw)) if best_score >= score => {
            Some((best_score, best_message, best_raw))
        }
        _ => Some((score, message, raw)),
    }
}

#[tauri::command]
pub async fn toggle_pause_task(
    app: AppHandle,
    state: State<'_, QueueState>,
    id: String,
) -> Result<bool, String> {
    let mut tasks = state.tasks.lock().await;
    if let Some(task) = tasks.get_mut(&id) {
        if task.pid == 0 {
            return Err("Le téléchargement est encore en file d'attente.".into());
        }
        task.paused = !task.paused;
        suspend_or_resume_process(task.pid, task.paused);
        emit_update(
            &app,
            &id,
            if task.paused { "paused" } else { "downloading" },
            -1.0,
            if task.paused {
                "En pause"
            } else {
                "Reprise..."
            },
            "-",
            None,
            None,
        );
        return Ok(task.paused);
    }
    Err("Tâche introuvable ou déjà terminée.".into())
}

#[tauri::command]
pub async fn cancel_task(
    app: AppHandle,
    state: State<'_, QueueState>,
    id: String,
    output_dir: String,
) -> Result<(), String> {
    let mut tasks = state.tasks.lock().await;
    if let Some(task) = tasks.get_mut(&id) {
        task.cancelled = true;
        let dir_to_clean = task.target_dir.clone();
        if task.paused {
            suspend_or_resume_process(task.pid, false);
        }
        if let Some(child) = task.child.take() {
            let _ = child.kill();
        } else {
            tasks.remove(&id);
        }
        cleanup_partial_files(&dir_to_clean);
    } else {
        cleanup_partial_files(&output_dir);
    }

    emit_update(&app, &id, "cancelled", 0.0, "-", "-", None, None);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{build_basic_args, video_sort_spec, Toolchain};
    use crate::engine::Attempt;
    use crate::models::DownloadRequest;

    fn sample_request(quality: &str) -> DownloadRequest {
        DownloadRequest {
            id: "test".into(),
            url: "https://example.com/video".into(),
            quality: quality.into(),
            container: "mp4".into(),
            codec_pref: "modern".into(),
            rate_limit: String::new(),
            output_dir: "C:\\out".into(),
            playlist_subfolder: None,
            audio_format: "mp3".into(),
            audio_bitrate: "192K".into(),
            embed_subtitles: true,
            subtitle_lang: "fr".into(),
            sponsorblock: true,
            embed_chapters: true,
            split_chapters: true,
            clip_start: "00:10".into(),
            clip_end: "00:20".into(),
            filename_template: String::new(),
            cookies_browser: String::new(),
            cookies_file_path: String::new(),
        }
    }

    #[test]
    fn mp4_sorting_avoids_vp9_and_opus() {
        let sort = video_sort_spec("modern", "mp4").unwrap();
        assert!(sort.contains("av01"), "{sort}");
        assert!(sort.contains("acodec:m4a"), "{sort}");
        assert!(!sort.contains("vp9"), "{sort}");
        assert!(!sort.contains("opus"), "{sort}");
    }

    #[test]
    fn webm_sorting_avoids_h264_and_aac() {
        let sort = video_sort_spec("modern", "webm").unwrap();
        assert!(sort.contains("vp9"), "{sort}");
        assert!(sort.contains("acodec:opus"), "{sort}");
        assert!(!sort.contains("h264"), "{sort}");
        assert!(!sort.contains("m4a"), "{sort}");
    }

    #[test]
    fn mkv_accepts_every_codec() {
        let sort = video_sort_spec("modern", "mkv").unwrap();
        assert!(sort.contains("av01"), "{sort}");
        assert!(sort.contains("acodec:opus"), "{sort}");
    }

    #[test]
    fn basic_fallback_avoids_every_ffmpeg_step() {
        let req = sample_request("720");
        let attempt = Attempt {
            label: "test",
            extractor_args: None,
            use_cookies: false,
        };
        let tools = Toolchain {
            js_runtime: None,
            ffmpeg: None,
        };
        let args = build_basic_args(&req, "C:\\out", "C:\\cache", None, &attempt, &tools);
        let joined = args.join(" ");

        assert!(joined.contains("best[ext=mp4]"), "{joined}");
        assert!(!joined.contains("--merge-output-format"), "{joined}");
        assert!(!joined.contains("--embed-metadata"), "{joined}");
        assert!(!joined.contains("--embed-subs"), "{joined}");
        assert!(!joined.contains("--sponsorblock-remove"), "{joined}");
        assert!(!joined.contains("--download-sections"), "{joined}");
    }
}
