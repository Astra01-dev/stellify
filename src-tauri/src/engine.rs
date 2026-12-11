//! Resolution et capacites du moteur yt-dlp/FFmpeg.
//!
//! Ce module ne fait aucun appel reseau : il ne fait que localiser des binaires
//! et decrire les profils d'extraction YouTube. Il est volontairement pur afin
//! d'etre testable sans Tauri.

use std::path::{Path, PathBuf};

/// Profil d'extraction alternatif pour YouTube.
///
/// `extractor_args` est passe tel quel a `--extractor-args`.
/// `use_cookies` permet de couper les cookies sur les tentatives de repli :
/// une session expiree est une cause frequente de reponse player invalide.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attempt {
    pub label: &'static str,
    pub extractor_args: Option<&'static str>,
    pub use_cookies: bool,
}

/// Ordre de repli pour YouTube.
///
/// On evite volontairement les clients `tv` et `web` : ils renvoient
/// "The page needs to be reloaded." (tv/tv_simply) ou provoquent un bug interne
/// (`new_player_ytcfg`) sur les versions recentes de yt-dlp.
pub fn youtube_attempts() -> Vec<Attempt> {
    vec![
        Attempt {
            label: "client par défaut",
            extractor_args: None,
            use_cookies: true,
        },
        Attempt {
            label: "visionos/tv_samsung/android/ios",
            extractor_args: Some("youtube:player_client=visionos,tv_samsung,android,ios"),
            use_cookies: true,
        },
        Attempt {
            label: "android/ios sans cookies",
            extractor_args: Some("youtube:player_client=android,ios"),
            use_cookies: false,
        },
        Attempt {
            label: "tv_simply/android sans cookies",
            extractor_args: Some("youtube:player_client=tv_simply,android"),
            use_cookies: false,
        },
    ]
}

/// Profils a essayer pour une URL donnee.
pub fn attempts_for(url: &str) -> Vec<Attempt> {
    if is_youtube_url(url) {
        youtube_attempts()
    } else {
        vec![Attempt {
            label: "standard",
            extractor_args: None,
            use_cookies: true,
        }]
    }
}

/// Vrai si l'URL cible YouTube (et donc si les profils de repli ont un sens).
pub fn is_youtube_url(url: &str) -> bool {
    match host_of(url) {
        Some(host) => {
            host == "youtu.be"
                || host == "youtube.com"
                || host.ends_with(".youtube.com")
                || host == "youtube-nocookie.com"
                || host.ends_with(".youtube-nocookie.com")
        }
        None => false,
    }
}

fn host_of(url: &str) -> Option<String> {
    let rest = url.trim().split_once("://").map(|(_, r)| r).unwrap_or(url);
    let authority = rest
        .split(['/', '?', '#'])
        .next()
        .filter(|s| !s.is_empty())?;
    let host = authority.rsplit('@').next()?;
    let host = host.split(':').next()?.trim().to_ascii_lowercase();
    if host.is_empty() {
        None
    } else {
        Some(host)
    }
}

const RETRYABLE_PATTERNS: [&str; 6] = [
    "page needs to be reloaded",
    "player response",
    "requested format is not available",
    "http error 403",
    "unable to extract",
    "nsig",
];

/// Erreurs pour lesquelles changer de profil client peut debloquer la situation.
pub fn is_retryable_error(raw_stderr: &str) -> bool {
    let lower = raw_stderr.to_ascii_lowercase();
    RETRYABLE_PATTERNS.iter().any(|p| lower.contains(p))
}

/// Donne un score au stderr pour garder le message le plus informatif quand
/// toutes les tentatives echouent.
pub fn error_informative_score(raw_stderr: &str) -> usize {
    let lower = raw_stderr.to_ascii_lowercase();
    let mut score = raw_stderr.lines().count().min(300) / 10;
    if lower.contains("error:") {
        score += 20;
    }
    score
        + RETRYABLE_PATTERNS
            .iter()
            .filter(|p| lower.contains(*p))
            .count()
            * 5
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JsRuntime {
    pub kind: &'static str,
    pub path: PathBuf,
}

impl JsRuntime {
    pub fn args(&self) -> Vec<String> {
        vec![
            "--js-runtimes".into(),
            format!("{}:{}", self.kind, self.path.display()),
        ]
    }

    pub fn describe(&self) -> String {
        format!("{} ({})", self.kind, self.path.display())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EngineSource {
    /// Binaire embarque par Tauri (externalBin).
    Sidecar,
    /// Binaire trouve dans le PATH (winget, scoop, chocolatey, build local...).
    System,
}

#[derive(Clone, Debug)]
pub struct Engine {
    pub source: EngineSource,
    pub path: Option<PathBuf>,
}

impl Engine {
    pub fn is_sidecar(&self) -> bool {
        matches!(self.source, EngineSource::Sidecar)
    }

    pub fn describe(&self) -> String {
        match (&self.source, &self.path) {
            (EngineSource::Sidecar, Some(p)) => format!("sidecar ({})", p.display()),
            (EngineSource::Sidecar, None) => "sidecar (introuvable)".to_string(),
            (EngineSource::System, Some(p)) => format!("systeme ({})", p.display()),
            (EngineSource::System, None) => "systeme (PATH)".to_string(),
        }
    }
}

fn exe_name(stem: &str) -> String {
    if cfg!(windows) {
        format!("{stem}.exe")
    } else {
        stem.to_string()
    }
}

/// Un binaire present mais vide (telechargement interrompu, quarantaine
/// antivirus, copie incomplete) est inutilisable : on l'ignore pour continuer
/// la recherche au lieu de produire un echec incomprehensible plus tard.
fn is_usable_binary(path: &Path) -> bool {
    path.is_file() && path.metadata().map(|meta| meta.len() > 0).unwrap_or(false)
}

/// Cherche un executable dans le PATH.
pub fn find_in_path(stem: &str) -> Option<PathBuf> {
    let file = exe_name(stem);
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(&file);
        if is_usable_binary(&candidate) {
            return Some(candidate);
        }
    }
    None
}

fn windows_extra_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let local = PathBuf::from(local);
        dirs.push(local.join("Programs").join("deno"));
        dirs.push(local.join("deno").join("bin"));
        dirs.push(local.join("Microsoft").join("WinGet").join("Links"));
        dirs.push(local.join("pnpm"));
    }
    if let Some(program_data) = std::env::var_os("PROGRAMDATA") {
        dirs.push(PathBuf::from(program_data).join("chocolatey").join("bin"));
    }
    dirs.push(PathBuf::from(r"C:\Program Files\nodejs"));
    dirs.push(PathBuf::from(r"C:\Program Files (x86)\nodejs"));
    dirs.push(PathBuf::from(r"C:\ProgramData\chocolatey\bin"));
    dirs
}

/// Detecte un runtime JavaScript compatible yt-dlp.
///
/// Ordre : `deno` a cote du sidecar, `deno` dans le PATH, `node` a cote du
/// sidecar, `node` dans le PATH, puis emplacements Windows standards.
pub fn resolve_js_runtime(search_dirs: &[PathBuf]) -> Option<JsRuntime> {
    let mut dirs: Vec<PathBuf> = search_dirs.to_vec();
    if let Some(path_var) = std::env::var_os("PATH") {
        dirs.extend(std::env::split_paths(&path_var));
    }
    dirs.extend(windows_extra_dirs());

    for stem_and_kind in [("deno", "deno"), ("node", "node")] {
        for dir in &dirs {
            let candidate = dir.join(exe_name(stem_and_kind.0));
            if is_usable_binary(&candidate) {
                return Some(JsRuntime {
                    kind: stem_and_kind.1,
                    path: candidate,
                });
            }
        }
    }
    None
}

/// Localise FFmpeg (a cote du sidecar, puis dans le PATH).
pub fn resolve_ffmpeg(search_dirs: &[PathBuf]) -> Option<PathBuf> {
    for dir in search_dirs {
        let candidate = dir.join(exe_name("ffmpeg"));
        if is_usable_binary(&candidate) {
            return Some(candidate);
        }
    }
    find_in_path("ffmpeg")
}

/// Determine quel moteur yt-dlp utiliser.
///
/// Le sidecar passe en premier ; si l'archive du binaire a disparu du dossier de
/// l'application, on retombe sur le `yt-dlp` du PATH (parite avec la CLI).
pub fn resolve_engine(search_dirs: &[PathBuf]) -> Engine {
    for dir in search_dirs {
        let candidate = dir.join(exe_name("yt-dlp"));
        if is_usable_binary(&candidate) {
            return Engine {
                source: EngineSource::Sidecar,
                path: Some(candidate),
            };
        }
    }
    match find_in_path("yt-dlp") {
        Some(path) => Engine {
            source: EngineSource::System,
            path: Some(path),
        },
        None => Engine {
            source: EngineSource::Sidecar,
            path: None,
        },
    }
}

/// Vrai si le chemin designe un dossier inscriptible (utilise avant `-U`).
pub fn dir_is_writable(dir: &Path) -> bool {
    let probe = dir.join(".stellify-write-test");
    match std::fs::write(&probe, b"ok") {
        Ok(_) => {
            let _ = std::fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_youtube_hosts() {
        assert!(is_youtube_url(
            "https://www.youtube.com/watch?v=mXL0la2yYrY"
        ));
        assert!(is_youtube_url("https://youtu.be/mXL0la2yYrY?t=4"));
        assert!(is_youtube_url("https://music.youtube.com/watch?v=abc"));
        assert!(is_youtube_url("https://www.youtube-nocookie.com/embed/abc"));
        assert!(!is_youtube_url("https://vimeo.com/12345"));
        assert!(!is_youtube_url("https://example.com/?next=youtube.com"));
        assert!(!is_youtube_url("not a url"));
    }

    #[test]
    fn flags_retryable_errors() {
        assert!(is_retryable_error(
            "ERROR: [youtube] mXL0la2yYrY: The page needs to be reloaded."
        ));
        assert!(is_retryable_error("ERROR: HTTP Error 403: Forbidden"));
        assert!(is_retryable_error(
            "ERROR: [youtube] x: Requested format is not available"
        ));
        assert!(!is_retryable_error("ERROR: [youtube] x: Video unavailable"));
        assert!(!is_retryable_error("ERROR: Private video"));
    }

    #[test]
    fn youtube_profiles_avoid_tv_and_web() {
        // `tv` et `web` sont connus pour casser l'extraction : interdits.
        for attempt in youtube_attempts() {
            if let Some(args) = attempt.extractor_args {
                let clients = args
                    .split_once("player_client=")
                    .map(|(_, c)| c)
                    .unwrap_or_default();
                let tokens: Vec<&str> = clients.split(',').collect();
                assert!(!tokens.contains(&"tv"), "profil interdit : {}", args);
                assert!(!tokens.contains(&"web"), "profil interdit : {}", args);
            }
        }
    }

    #[test]
    fn non_youtube_urls_get_single_profile() {
        let profiles = attempts_for("https://vimeo.com/12345");
        assert_eq!(profiles.len(), 1);
        assert!(profiles[0].use_cookies);
        assert!(profiles[0].extractor_args.is_none());
    }

    #[test]
    fn last_youtube_profile_drops_cookies() {
        let profiles = youtube_attempts();
        assert!(profiles[2].use_cookies == false);
        assert!(profiles[3].use_cookies == false);
    }

    #[test]
    fn score_prefers_error_lines() {
        let noisy = "WARNING: something\nVERSION: 1\n";
        let clear = "ERROR: [youtube] abc: The page needs to be reloaded.\n";
        assert!(error_informative_score(clear) > error_informative_score(noisy));
    }
}
