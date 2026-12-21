use crate::commands::engine_search_dirs;
use crate::engine::{self, Attempt, JsRuntime};
use crate::models::{DownloadRequest, TaskUpdatePayload};
use crate::process::suspend_or_resume_process;
use crate::state::{ActiveTask, QueueState};
use crate::utils::{
    cleanup_partial_files, humanize_ytdlp_error, is_ffmpeg_merge_failure, is_ffmpeg_missing,
    resolve_target_dir, validate_local_cookies_file,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_shell::process::CommandEvent;
use tauri_plugin_shell::ShellExt;
use tokio::time::MissedTickBehavior;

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

#[derive(Default)]
struct UpdateExtra {
    indeterminate: bool,
    downloaded_bytes: Option<u64>,
    subtitles_status: Option<String>,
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
    emit_update_extra(
        app,
        id,
        status,
        percent,
        speed,
        eta,
        error_message,
        file_path,
        UpdateExtra::default(),
    );
}

#[allow(clippy::too_many_arguments)]
fn emit_update_extra(
    app: &AppHandle,
    id: &str,
    status: &str,
    percent: f64,
    speed: &str,
    eta: &str,
    error_message: Option<String>,
    file_path: Option<String>,
    extra: UpdateExtra,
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
            indeterminate: extra.indeterminate,
            downloaded_bytes: extra.downloaded_bytes,
            subtitles_status: extra.subtitles_status,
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
        "PROGRESS:%(progress._percent_str)s|%(progress._speed_str)s|%(progress._eta_str)s|%(progress.downloaded_bytes)s|%(progress.total_bytes)s|%(progress.total_bytes_estimate)s".into(),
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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum SubtitlesStatus {
    Verified,
    Missing,
    None,
}

impl SubtitlesStatus {
    fn as_str(self) -> &'static str {
        match self {
            SubtitlesStatus::Verified => "verified",
            SubtitlesStatus::Missing => "missing",
            SubtitlesStatus::None => "none",
        }
    }
}

enum AttemptResult {
    Completed {
        file_path: Option<String>,
        subtitles: SubtitlesStatus,
    },
    Cancelled,
    Failed {
        friendly: String,
        raw: String,
        retryable: bool,
    },
    SpawnFailed(String),
}

fn subtitles_requested(req: &DownloadRequest) -> bool {
    req.embed_subtitles && req.quality != "audio"
}

/// yt-dlp signale explicitement l'absence ou l'echec des sous-titres.
fn log_reports_missing_subtitles(log: &str) -> bool {
    let lower = log.to_ascii_lowercase();
    if lower.contains("there are no subtitles")
        || lower.contains("unable to download video subtitles")
        || lower.contains("no subtitle formats found")
    {
        return true;
    }
    lower.lines().any(|line| {
        line.contains("subtitle")
            && (line.contains("warning")
                || line.contains("no subtitles")
                || line.contains("unable")
                || line.contains("failed")
                || line.contains("skipping"))
    })
}

const SUBTITLE_EXTENSIONS: [&str; 5] = ["srt", "vtt", "ass", "ssa", "lrc"];

fn is_non_empty_subtitle_file(path: &Path) -> bool {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase());
    let Some(ext) = ext else { return false };
    if !SUBTITLE_EXTENSIONS.contains(&ext.as_str()) {
        return false;
    }
    fs::metadata(path)
        .map(|m| m.is_file() && m.len() > 0)
        .unwrap_or(false)
}

/// Fichiers de sous-titres non vides associes au fichier final (`Titre.fr.srt`, ...).
fn subtitle_files_beside(media_path: &Path) -> bool {
    let Some(dir) = media_path.parent() else {
        return false;
    };
    let Some(stem) = media_path.file_stem().and_then(|s| s.to_str()) else {
        return false;
    };
    let prefix = format!("{stem}.");
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    entries.flatten().any(|entry| {
        let name = entry.file_name().to_string_lossy().to_string();
        name.starts_with(&prefix) && is_non_empty_subtitle_file(&entry.path())
    })
}

/// Repli quand le nom final n'est pas connu : tout sous-titre non vide ecrit
/// pendant cette tentative dans le dossier de sortie.
fn subtitle_files_downloaded_since(dir: &str, since: SystemTime) -> bool {
    let threshold = since.checked_sub(Duration::from_secs(2)).unwrap_or(since);
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    entries.flatten().any(|entry| {
        let path = entry.path();
        if !is_non_empty_subtitle_file(&path) {
            return false;
        }
        fs::metadata(&path)
            .and_then(|m| m.modified())
            .map(|modified| modified >= threshold)
            .unwrap_or(false)
    })
}

/// Sous-titres incrustes dans le media final (cas `--embed-subs` ou le fichier
/// `.srt` externe peut avoir ete supprime apres incorporation).
fn has_embedded_subtitles(tools: &Toolchain, media_path: &Path) -> bool {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(ffmpeg) = &tools.ffmpeg {
        if let Some(dir) = ffmpeg.parent() {
            candidates.push(dir.join(if cfg!(windows) { "ffprobe.exe" } else { "ffprobe" }));
        }
    }
    candidates.push(PathBuf::from(if cfg!(windows) {
        "ffprobe.exe"
    } else {
        "ffprobe"
    }));

    for probe in candidates {
        let mut command = std::process::Command::new(&probe);
        command
            .args([
                "-v",
                "error",
                "-select_streams",
                "s",
                "-show_entries",
                "stream=index",
                "-of",
                "csv=p=0",
            ])
            .arg(media_path)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000);
        }
        let Ok(output) = command.output() else {
            continue;
        };
        if output.status.success() && !String::from_utf8_lossy(&output.stdout).trim().is_empty() {
            return true;
        }
    }
    false
}

fn resolve_subtitles_status(
    req: &DownloadRequest,
    tools: &Toolchain,
    final_file_path: Option<&str>,
    final_dir: &str,
    log: &str,
    started: SystemTime,
) -> SubtitlesStatus {
    if !subtitles_requested(req) {
        return SubtitlesStatus::None;
    }

    let log_missing = log_reports_missing_subtitles(log);
    let verified = match final_file_path.map(str::trim).filter(|p| !p.is_empty()) {
        Some(path) => {
            let media_path = Path::new(path);
            subtitle_files_beside(media_path)
                || (media_path.is_file() && has_embedded_subtitles(tools, media_path))
        }
        None => subtitle_files_downloaded_since(final_dir, started),
    };

    if verified {
        SubtitlesStatus::Verified
    } else {
        // `log_missing` documente la cause cote yt-dlp ; sans fichier non vide
        // sur le disque (ni piste incrustee), on ne certifie rien.
        let _ = log_missing;
        SubtitlesStatus::Missing
    }
}

fn parse_progress_percent(raw: &str) -> Option<f64> {
    let cleaned = raw.trim().trim_end_matches('%').trim();
    if cleaned.is_empty() {
        return None;
    }
    cleaned.parse::<f64>().ok().filter(|p| p.is_finite())
}

fn parse_optional_u64(raw: &str) -> Option<u64> {
    let cleaned = raw.trim();
    if cleaned.is_empty()
        || cleaned.eq_ignore_ascii_case("na")
        || cleaned.eq_ignore_ascii_case("n/a")
        || cleaned.eq_ignore_ascii_case("none")
    {
        return None;
    }
    cleaned.parse::<u64>().ok()
}

fn sanitize_progress_field(raw: &str) -> String {
    let cleaned = raw.trim();
    if cleaned.is_empty()
        || cleaned.eq_ignore_ascii_case("na")
        || cleaned.eq_ignore_ascii_case("n/a")
        || cleaned.eq_ignore_ascii_case("none")
        || cleaned.eq_ignore_ascii_case("unknown")
    {
        "-".to_string()
    } else {
        cleaned.to_string()
    }
}

/// Taille cumulee des fichiers partiels (`.part`, fragments, `.ytdl`...) :
/// repli quand yt-dlp n'emet aucun pourcentage exploitable.
fn partial_bytes_in_dir(dir: &str) -> u64 {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            if !path.is_file() {
                return None;
            }
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            let partial = name.ends_with(".part")
                || name.contains(".part-frag")
                || name.ends_with(".ytdl")
                || name.ends_with(".temp")
                || name.ends_with(".tmp");
            if partial {
                entry.metadata().ok().map(|m| m.len())
            } else {
                None
            }
        })
        .sum()
}

fn format_transfer_rate(bytes_per_sec: f64) -> String {
    if !bytes_per_sec.is_finite() || bytes_per_sec <= 0.0 {
        return "-".to_string();
    }
    const KIB: f64 = 1024.0;
    const MIB: f64 = 1024.0 * 1024.0;
    if bytes_per_sec >= MIB {
        format!("{:.1} Mo/s", bytes_per_sec / MIB)
    } else if bytes_per_sec >= KIB {
        format!("{:.0} Ko/s", bytes_per_sec / KIB)
    } else {
        format!("{:.0} o/s", bytes_per_sec)
    }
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
    tools: &Toolchain,
    final_dir: &str,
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

    let started = SystemTime::now();

    emit_update_extra(
        app,
        &req.id,
        "downloading",
        0.0,
        "Connexion...",
        "-",
        None,
        None,
        UpdateExtra {
            indeterminate: true,
            ..Default::default()
        },
    );

    let mut stdout_buf = String::new();
    let mut stderr_buffer = String::new();
    let mut log_buffer = String::new();
    let mut final_file_path: Option<String> = None;

    let mut last_structured_at: Option<Instant> = None;
    let mut last_emit_at: Option<Instant> = None;
    let mut last_disk_sample: Option<(Instant, u64)> = None;
    let mut post_download_phase = false;

    let mut ticker = tokio::time::interval(Duration::from_millis(400));
    ticker.set_missed_tick_behavior(MissedTickBehavior::Skip);

    loop {
        tokio::select! {
            maybe_event = rx.recv() => {
                let Some(event) = maybe_event else { break };
                match event {
                    CommandEvent::Stdout(line_bytes) => {
                        let text = String::from_utf8_lossy(&line_bytes).to_string();
                        if !text.is_empty() {
                            log_buffer.push_str(&text);
                            stdout_buf.push_str(&text);
                        }

                        // Decoupage robuste quel que soit le decoupage des chunks
                        // du plugin : lignes terminees par \n ou \r (progression).
                        let mut lines: Vec<String> = Vec::new();
                        while let Some(idx) = stdout_buf.find(|c| c == '\n' || c == '\r') {
                            let line = stdout_buf[..idx].to_string();
                            let sep_len = stdout_buf[idx..]
                                .chars()
                                .next()
                                .map(|c| c.len_utf8())
                                .unwrap_or(1);
                            stdout_buf.drain(..idx + sep_len);
                            if !line.trim().is_empty() {
                                lines.push(line);
                            }
                        }

                        for line in lines {
                            if let Some(fpath) = line.strip_prefix("FINALPATH:") {
                                final_file_path = Some(fpath.trim().to_string());
                                continue;
                            }

                            if let Some(data) = line.strip_prefix("PROGRESS:") {
                                let parts: Vec<&str> = data.trim().split('|').collect();
                                if parts.len() < 3 {
                                    continue;
                                }
                                let downloaded =
                                    parts.get(3).and_then(|v| parse_optional_u64(v));
                                let total = parts
                                    .get(4)
                                    .and_then(|v| parse_optional_u64(v))
                                    .or_else(|| parts.get(5).and_then(|v| parse_optional_u64(v)));
                                let (percent, indeterminate) =
                                    match parse_progress_percent(parts[0]) {
                                        Some(p) => (p.clamp(0.0, 100.0), false),
                                        None => match (downloaded, total) {
                                            (Some(done), Some(all)) if all > 0 => (
                                                ((done as f64 / all as f64) * 100.0)
                                                    .clamp(0.0, 100.0),
                                                false,
                                            ),
                                            _ => (0.0, true),
                                        },
                                    };

                                last_structured_at = Some(Instant::now());
                                let is_paused = {
                                    let tasks = state.tasks.lock().await;
                                    tasks.get(&req.id).map(|t| t.paused).unwrap_or(false)
                                };
                                let due = last_emit_at
                                    .map(|t| t.elapsed() >= Duration::from_millis(120))
                                    .unwrap_or(true);
                                if !is_paused && due {
                                    last_emit_at = Some(Instant::now());
                                    let speed = sanitize_progress_field(parts[1]);
                                    let eta = sanitize_progress_field(parts[2]);
                                    emit_update_extra(
                                        app,
                                        &req.id,
                                        "downloading",
                                        percent,
                                        &speed,
                                        &eta,
                                        None,
                                        None,
                                        UpdateExtra {
                                            indeterminate,
                                            downloaded_bytes: downloaded,
                                            subtitles_status: None,
                                        },
                                    );
                                }
                                continue;
                            }

                            let is_merging =
                                line.contains("[Merger]") || line.contains("[VideoRemuxer]");
                            let is_post = line.contains("[ExtractAudio]")
                                || line.contains("[VideoConvertor]")
                                || line.contains("[EmbedSubtitle]")
                                || line.contains("[EmbedThumbnail]")
                                || line.contains("[SplitChapters]")
                                || line.contains("[Metadata]");
                            if is_merging || is_post {
                                post_download_phase = true;
                                let (status, label) = if is_merging {
                                    ("merging", "Fusion des pistes (FFmpeg)...")
                                } else {
                                    (
                                        "postprocessing",
                                        "Post-traitement (sous-titres, métadonnées)...",
                                    )
                                };
                                emit_update_extra(
                                    app,
                                    &req.id,
                                    status,
                                    100.0,
                                    label,
                                    "-",
                                    None,
                                    None,
                                    UpdateExtra {
                                        indeterminate: true,
                                        ..Default::default()
                                    },
                                );
                            }
                        }

                        // Premier octet recu sans ligne PROGRESS exploitable :
                        // on signale explicitement l'activite de telechargement.
                        if final_file_path.is_none()
                            && last_structured_at.is_none()
                            && last_emit_at.is_none()
                            && !post_download_phase
                        {
                            let bytes = partial_bytes_in_dir(final_dir);
                            last_emit_at = Some(Instant::now());
                            emit_update_extra(
                                app,
                                &req.id,
                                "downloading",
                                0.0,
                                "Téléchargement en cours...",
                                "-",
                                None,
                                None,
                                UpdateExtra {
                                    indeterminate: true,
                                    downloaded_bytes: if bytes > 0 { Some(bytes) } else { None },
                                    subtitles_status: None,
                                },
                            );
                        }
                    }
                    CommandEvent::Stderr(err_bytes) => {
                        let text = String::from_utf8_lossy(&err_bytes).to_string();
                        log_buffer.push_str(&text);
                        stderr_buffer.push_str(&text);
                    }
                    CommandEvent::Terminated(payload) => {
                        let leftover = std::mem::take(&mut stdout_buf);
                        for line in leftover.split(['\r', '\n']) {
                            if let Some(fpath) = line.strip_prefix("FINALPATH:") {
                                final_file_path = Some(fpath.trim().to_string());
                            }
                        }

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
                            let subtitles = resolve_subtitles_status(
                                req,
                                tools,
                                final_file_path.as_deref(),
                                final_dir,
                                &log_buffer,
                                started,
                            );
                            return AttemptResult::Completed {
                                file_path: final_file_path,
                                subtitles,
                            };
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
            _ = ticker.tick() => {
                // Repli : fichier .part qui grossit sans PROGRESS structure.
                let recent = last_structured_at
                    .map(|t| t.elapsed() < Duration::from_millis(1200))
                    .unwrap_or(false);
                if recent || post_download_phase {
                    continue;
                }
                let paused = {
                    let tasks = state.tasks.lock().await;
                    tasks.get(&req.id).map(|t| t.paused).unwrap_or(false)
                };
                if paused {
                    continue;
                }
                let bytes = partial_bytes_in_dir(final_dir);
                if bytes == 0 {
                    continue;
                }
                let now = Instant::now();
                let rate = last_disk_sample.and_then(|(t, prev)| {
                    let dt = now.duration_since(t).as_secs_f64();
                    if dt > 0.15 && bytes >= prev {
                        Some((bytes - prev) as f64 / dt)
                    } else {
                        None
                    }
                });
                last_disk_sample = Some((now, bytes));
                let due = last_emit_at
                    .map(|t| t.elapsed() >= Duration::from_millis(350))
                    .unwrap_or(true);
                if due {
                    last_emit_at = Some(now);
                    let speed = rate
                        .map(format_transfer_rate)
                        .unwrap_or_else(|| "-".to_string());
                    emit_update_extra(
                        app,
                        &req.id,
                        "downloading",
                        0.0,
                        &speed,
                        "-",
                        None,
                        None,
                        UpdateExtra {
                            indeterminate: true,
                            downloaded_bytes: Some(bytes),
                            subtitles_status: None,
                        },
                    );
                }
            }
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

        let result = run_attempt(
            &app,
            &state,
            &req,
            &engine_choice,
            &tools,
            &final_dir,
            args,
        )
        .await;

        match result {
            AttemptResult::Completed {
                file_path,
                subtitles,
            } => {
                state.tasks.lock().await.remove(&req.id);
                emit_update_extra(
                    &app,
                    &req.id,
                    "completed",
                    100.0,
                    "-",
                    "00:00",
                    None,
                    file_path,
                    UpdateExtra {
                        subtitles_status: Some(subtitles.as_str().to_string()),
                        ..Default::default()
                    },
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

        match run_attempt(
            &app,
            &state,
            &req,
            &engine_choice,
            &tools,
            &final_dir,
            args,
        )
        .await
        {
            AttemptResult::Completed {
                file_path,
                subtitles,
            } => {
                state.tasks.lock().await.remove(&req.id);
                emit_update_extra(
                    &app,
                    &req.id,
                    "completed",
                    100.0,
                    "-",
                    "00:00",
                    None,
                    file_path,
                    UpdateExtra {
                        subtitles_status: Some(subtitles.as_str().to_string()),
                        ..Default::default()
                    },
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

        match run_attempt(
            &app,
            &state,
            &req,
            &engine_choice,
            &tools,
            &final_dir,
            args,
        )
        .await
        {
            AttemptResult::Completed {
                file_path,
                subtitles,
            } => {
                state.tasks.lock().await.remove(&req.id);
                emit_update_extra(
                    &app,
                    &req.id,
                    "completed",
                    100.0,
                    "-",
                    "00:00",
                    None,
                    file_path,
                    UpdateExtra {
                        subtitles_status: Some(subtitles.as_str().to_string()),
                        ..Default::default()
                    },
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
    use super::{
        build_basic_args, build_ytdlp_args, log_reports_missing_subtitles, resolve_subtitles_status,
        video_sort_spec, SubtitlesStatus, Toolchain,
    };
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

    #[test]
    fn subtitles_logs_detect_explicit_failures() {
        assert!(log_reports_missing_subtitles(
            "WARNING: There are no subtitles for the requested languages"
        ));
        assert!(log_reports_missing_subtitles(
            "ERROR: Unable to download video subtitles for 'fr': HTTP Error 429"
        ));
        assert!(log_reports_missing_subtitles(
            "WARNING: Failed to download subtitles"
        ));
        assert!(!log_reports_missing_subtitles(
            "[info] Writing video subtitles to: video.fr.srt"
        ));
    }

    #[test]
    fn subtitles_disk_verification_requires_non_empty_matching_file() {
        let root = std::env::temp_dir().join(format!("stellify-subs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let dir = root.to_string_lossy().to_string();
        let media = root.join("Video test.mp4");
        let media_str = media.to_string_lossy().to_string();

        let req = sample_request("720");
        let tools = Toolchain {
            js_runtime: None,
            ffmpeg: None,
        };
        let started = std::time::SystemTime::now();

        // Aucun fichier de sous-titres -> missing, meme si le log ne dit rien.
        assert_eq!(
            resolve_subtitles_status(&req, &tools, Some(&media_str), &dir, "", started),
            SubtitlesStatus::Missing
        );

        // Fichier vide -> ignore.
        std::fs::write(root.join("Video test.fr.srt"), b"").unwrap();
        assert_eq!(
            resolve_subtitles_status(
                &req,
                &tools,
                Some(&media_str),
                &dir,
                "WARNING: There are no subtitles",
                started
            ),
            SubtitlesStatus::Missing
        );

        // Fichier non vide correspondant au fichier final -> verified.
        std::fs::write(
            root.join("Video test.fr.srt"),
            b"1\n00:00:00,000 --> 00:00:01,000\nBonjour\n",
        )
        .unwrap();
        assert_eq!(
            resolve_subtitles_status(&req, &tools, Some(&media_str), &dir, "", started),
            SubtitlesStatus::Verified
        );

        // Option desactivee -> none.
        let mut no_subs = sample_request("720");
        no_subs.embed_subtitles = false;
        assert_eq!(
            resolve_subtitles_status(&no_subs, &tools, Some(&media_str), &dir, "", started),
            SubtitlesStatus::None
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn embed_subs_args_and_progress_template_expose_bytes() {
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
        let args = build_ytdlp_args(&req, "C:\\out", "C:\\cache", None, &attempt, &tools, None);
        let joined = args.join(" ");

        assert!(joined.contains("--write-subs"), "{joined}");
        assert!(joined.contains("--embed-subs"), "{joined}");
        assert!(joined.contains("progress.downloaded_bytes"), "{joined}");
        assert!(joined.contains("progress.total_bytes"), "{joined}");
    }
}
