# 01 · Architecture moteur yt-dlp

Lié à [[00-Index-Stellify]] · voir aussi [[04-Decisions-et-Pieges]].

- `engine.rs` (pur, testé) : `resolve_js_runtime` (deno puis node), `resolve_ffmpeg`, `resolve_engine` (sidecar puis PATH), `youtube_attempts`, `is_retryable_error`, `error_informative_score` ; `is_usable_binary` ignore les binaires vides (téléchargement interrompu/quarantaine).
- Profils YouTube, sans `tv`/`web` : défaut → `visionos,tv_samsung,android,ios` → `android,ios` sans cookies → `tv_simply,android` sans cookies.
- `commands/download.rs` : `build_ytdlp_args` (`--continue`, `--extractor-retries 2`, `--retries 5`, `--fragment-retries 5`, `--ffmpeg-location`), tri des codecs aligné sur le conteneur (MP4 → av01/h264 + m4a, WebM → vp9/av01 + opus), `run_attempt` puis boucle de tentatives dans `enqueue_download` (annulation vérifiée entre essais, erreur la plus informative conservée), repli automatique en MKV si le merge FFmpeg échoue, puis dernier recours `build_basic_args` (fichier déjà muxé, sans post-traitement) si FFmpeg manque/bloque. Dossier de sortie et cache recréés avant chaque téléchargement.
- `commands/inspect.rs` : mêmes profils/runtime pour `inspect_url` et `download_thumbnail_only`.
- `commands/system.rs` : `get_engine_report` (diagnostic sans cookies) et `update_ytdlp_binary` (refuse un binaire système, vérifie l'écriture, compare avant/après).
- `utils.rs` : `humanize_ytdlp_error` → `[ACTION:RETRY]`, `[ACTION:SETTINGS]`, `[ACTION:AUTO_QUALITY]` ; le détail FFmpeg réel est désormais affiché (plus de message générique), `is_ffmpeg_missing` couvre FFmpeg/FFprobe absent ou bloqué, `is_ffmpeg_merge_failure` déclenche le repli MKV.
- Front : `QueueList.svelte` (`parseErrorAction`, bouton « Réessayer (autre client) »), `SettingsView.svelte` (rapport moteur silencieux pour le signalement de bug).
- Progression `download.rs` : parsing ligne par ligne (`\r`/`\n`) des `PROGRESS:` (percent + `downloaded_bytes`/`total_bytes`), repli sur taille disque `.part` avec statut `downloading` indéterminé (`indeterminate`, `downloadedBytes`) puis `merging`/`postprocessing` et `completed`.
- Sous-titres : statut `subtitlesStatus: verified | missing | none` calculé par présence disque de fichiers non vides (`.srt`/`.vtt`/`.ass`/`.ssa`/`.lrc`) + lecture logs yt-dlp (`There are no subtitles`, `Unable to download video subtitles`) + repli piste incrustée via `ffprobe`.
