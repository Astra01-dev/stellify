use crate::models::{DownloadRequest, TaskUpdatePayload};
use crate::process::suspend_or_resume_process;
use crate::state::{ActiveTask, QueueState};
use crate::utils::{
    cleanup_partial_files, humanize_ytdlp_error, resolve_target_dir, validate_local_cookies_file,
};
use std::path::Path;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_shell::process::CommandEvent;
use tauri_plugin_shell::ShellExt;

fn build_ytdlp_args(
    req: &DownloadRequest,
    final_dir: &str,
    cache_str: &str,
    valid_cookies_file: Option<String>,
) -> Vec<String> {
    let format_arg = match req.quality.as_str() {
        "audio" => "bestaudio/best".to_string(),
        "worst" => "worstvideo+worstaudio/worst".to_string(),
        "best" => "bv*+ba/b".to_string(),
        q => format!("bv*[height<={q}]+ba/b[height<={q}]/bv*+ba/b"),
    };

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
    let output_template = format!("{}/{}.%(ext)s", final_dir, resolved_tpl);

    let mut args: Vec<String> = vec![
        "-f".into(),
        format_arg,
        "-o".into(),
        output_template,
        "--no-playlist".into(),
        "--continue".into(),
        "--concurrent-fragments".into(),
        "4".into(),
        "--cache-dir".into(),
        cache_str.to_string(),
        "--windows-filenames".into(),
        "--embed-metadata".into(),
        "--no-warnings".into(),
        "--newline".into(),
        "--print".into(),
        "after_move:FINALPATH:%(filepath)s".into(),
        "--progress-template".into(),
        "PROGRESS:%(progress._percent_str)s|%(progress._speed_str)s|%(progress._eta_str)s".into(),
    ];

    if let Some(cfile) = valid_cookies_file {
        args.extend(["--cookies".into(), cfile]);
    } else if !req.cookies_browser.trim().is_empty() && req.cookies_browser != "none" {
        args.extend(["--cookies-from-browser".into(), req.cookies_browser.clone()]);
    }

    if req.quality != "audio" {
        if req.codec_pref == "modern" {
            args.extend([
                "-S".into(),
                "vcodec:av01:vp9:h264,res,acodec:opus:m4a".into(),
            ]);
        } else if req.codec_pref == "compat" {
            args.extend(["-S".into(), "vcodec:h264,res,acodec:m4a".into()]);
        }

        let container = if ["mp4", "mkv", "webm"].contains(&req.container.as_str()) {
            req.container.clone()
        } else {
            "mp4".into()
        };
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
            let _ = app.emit(
                "task-update",
                TaskUpdatePayload {
                    id: req.id.clone(),
                    status: "error".into(),
                    percent: 0.0,
                    speed: "-".into(),
                    eta: "-".into(),
                    error_message: Some(full_msg.clone()),
                    file_path: None,
                },
            );
            return Err(full_msg);
        }
    };

    let final_dir = resolve_target_dir(&req.output_dir, &req.playlist_subfolder);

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

    let _ = app.emit(
        "task-update",
        TaskUpdatePayload {
            id: req.id.clone(),
            status: "queued".into(),
            percent: 0.0,
            speed: "En attente...".into(),
            eta: "-".into(),
            error_message: None,
            file_path: None,
        },
    );

    let _permit = state.limiter.acquire().await;

    {
        let mut tasks = state.tasks.lock().await;
        if let Some(t) = tasks.get(&req.id) {
            if t.cancelled {
                tasks.remove(&req.id);
                return Ok(());
            }
        }
    }

    let cache_dir = app
        .path()
        .app_cache_dir()
        .unwrap_or_else(|_| Path::new(&final_dir).to_path_buf());
    let cache_str = cache_dir.to_string_lossy().to_string();

    let args = build_ytdlp_args(&req, &final_dir, &cache_str, valid_cookies_file);

    let sidecar_cmd = app
        .shell()
        .sidecar("yt-dlp")
        .map_err(|e| e.to_string())?
        .args(args);

    let (mut rx, child) = sidecar_cmd
        .spawn()
        .map_err(|e| humanize_ytdlp_error(&e.to_string()))?;
    let pid = child.pid();

    {
        let mut tasks = state.tasks.lock().await;
        if let Some(t) = tasks.get_mut(&req.id) {
            if t.cancelled {
                let _ = child.kill();
                tasks.remove(&req.id);
                return Ok(());
            }
            t.child = Some(child);
            t.pid = pid;
        }
    }

    let _ = app.emit(
        "task-update",
        TaskUpdatePayload {
            id: req.id.clone(),
            status: "downloading".into(),
            percent: 0.0,
            speed: "Connexion...".into(),
            eta: "-".into(),
            error_message: None,
            file_path: None,
        },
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
                            let _ = app.emit(
                                "task-update",
                                TaskUpdatePayload {
                                    id: req.id.clone(),
                                    status: "downloading".into(),
                                    percent,
                                    speed: parts[1].trim().to_string(),
                                    eta: parts[2].trim().to_string(),
                                    error_message: None,
                                    file_path: None,
                                },
                            );
                        }
                    }
                } else if line.contains("[Merger]")
                    || line.contains("[ExtractAudio]")
                    || line.contains("[EmbedSubtitle]")
                    || line.contains("[EmbedThumbnail]")
                    || line.contains("[SplitChapters]")
                {
                    let _ = app.emit(
                        "task-update",
                        TaskUpdatePayload {
                            id: req.id.clone(),
                            status: "processing".into(),
                            percent: 100.0,
                            speed: "-".into(),
                            eta: "00:00".into(),
                            error_message: None,
                            file_path: None,
                        },
                    );
                }
            }
            CommandEvent::Stderr(err_bytes) => {
                stderr_buffer.push_str(&String::from_utf8_lossy(&err_bytes));
            }
            CommandEvent::Terminated(payload) => {
                let was_cancelled = {
                    let mut tasks = state.tasks.lock().await;
                    tasks
                        .remove(&req.id)
                        .map(|t| t.cancelled)
                        .unwrap_or(false)
                };

                if was_cancelled {
                    cleanup_partial_files(&final_dir);
                    let _ = app.emit(
                        "task-update",
                        TaskUpdatePayload {
                            id: req.id.clone(),
                            status: "cancelled".into(),
                            percent: 0.0,
                            speed: "-".into(),
                            eta: "-".into(),
                            error_message: None,
                            file_path: None,
                        },
                    );
                    return Ok(());
                }

                if payload.code == Some(0) {
                    let _ = app.emit(
                        "task-update",
                        TaskUpdatePayload {
                            id: req.id.clone(),
                            status: "completed".into(),
                            percent: 100.0,
                            speed: "-".into(),
                            eta: "00:00".into(),
                            error_message: None,
                            file_path: final_file_path,
                        },
                    );
                    return Ok(());
                } else {
                    let friendly = humanize_ytdlp_error(&stderr_buffer);
                    let _ = app.emit(
                        "task-update",
                        TaskUpdatePayload {
                            id: req.id.clone(),
                            status: "error".into(),
                            percent: 0.0,
                            speed: "-".into(),
                            eta: "-".into(),
                            error_message: Some(friendly.clone()),
                            file_path: None,
                        },
                    );
                    return Err(friendly);
                }
            }
            _ => {}
        }
    }

    Ok(())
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
        let _ = app.emit(
            "task-update",
            TaskUpdatePayload {
                id: id.clone(),
                status: if task.paused {
                    "paused".into()
                } else {
                    "downloading".into()
                },
                percent: -1.0,
                speed: if task.paused {
                    "En pause".into()
                } else {
                    "Reprise...".into()
                },
                eta: "-".into(),
                error_message: None,
                file_path: None,
            },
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

    let _ = app.emit(
        "task-update",
        TaskUpdatePayload {
            id,
            status: "cancelled".into(),
            percent: 0.0,
            speed: "-".into(),
            eta: "-".into(),
            error_message: None,
            file_path: None,
        },
    );
    Ok(())
}
