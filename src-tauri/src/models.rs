#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskUpdatePayload {
    pub id: String,
    pub status: String,
    pub percent: f64,
    pub speed: String,
    pub eta: String,
    pub error_message: Option<String>,
    pub file_path: Option<String>,
    pub indeterminate: bool,
    pub downloaded_bytes: Option<u64>,
    pub subtitles_status: Option<String>,
}

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistEntry {
    pub id: String,
    pub title: String,
    pub url: String,
    pub duration: String,
    pub thumbnail: String,
}

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InspectResult {
    pub is_playlist: bool,
    pub title: String,
    pub uploader: String,
    pub thumbnail: String,
    pub duration: String,
    pub entries: Vec<PlaylistEntry>,
}

#[derive(Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadRequest {
    pub id: String,
    pub url: String,
    pub quality: String,
    pub container: String,
    pub codec_pref: String,
    pub rate_limit: String,
    pub output_dir: String,
    pub playlist_subfolder: Option<String>,
    pub audio_format: String,
    pub audio_bitrate: String,
    pub embed_subtitles: bool,
    pub subtitle_lang: String,
    pub sponsorblock: bool,
    pub embed_chapters: bool,
    pub split_chapters: bool,
    pub clip_start: String,
    pub clip_end: String,
    pub filename_template: String,
    #[serde(default)]
    pub cookies_browser: String,
    #[serde(default)]
    pub cookies_file_path: String,
}
