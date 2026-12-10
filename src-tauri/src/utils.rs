use std::fs;
use std::path::Path;

pub fn sanitize_folder_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .filter(|c| !['<', '>', ':', '"', '/', '\\', '|', '?', '*'].contains(c))
        .collect();
    let trimmed = cleaned.trim().trim_end_matches('.');
    if trimmed.is_empty() {
        "Playlist".to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn resolve_target_dir(output_dir: &str, playlist_subfolder: &Option<String>) -> String {
    if let Some(ref sub) = playlist_subfolder {
        let clean_sub = sanitize_folder_name(sub);
        let target_path = Path::new(output_dir).join(clean_sub);
        let _ = fs::create_dir_all(&target_path);
        target_path.to_string_lossy().to_string()
    } else {
        output_dir.to_string()
    }
}

pub fn validate_local_cookies_file(raw_path: &str) -> Result<Option<String>, String> {
    let trimmed = raw_path.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }

    let path = Path::new(trimmed);
    if !path.is_absolute() {
        return Err("Le chemin du fichier cookies doit être un chemin absolu local.".into());
    }
    if path.extension().and_then(|e| e.to_str()).map(|e| e.to_lowercase()) != Some("txt".into()) {
        return Err("Seuls les fichiers texte (.txt) au format Netscape sont acceptés.".into());
    }
    let meta = fs::metadata(path)
        .map_err(|_| "Le fichier cookies.txt sélectionné est introuvable sur cet ordinateur.".to_string())?;
    if !meta.is_file() {
        return Err("Le chemin sélectionné n'est pas un fichier valide.".into());
    }
    if meta.len() > 2 * 1024 * 1024 {
        return Err("Fichier cookies.txt trop volumineux (limite : 2 Mo).".into());
    }

    Ok(Some(trimmed.to_string()))
}

pub fn format_duration_secs(secs_opt: Option<f64>) -> String {
    match secs_opt {
        Some(s) if s > 0.0 => {
            let total = s as u64;
            let h = total / 3600;
            let m = (total % 3600) / 60;
            let sec = total % 60;
            if h > 0 {
                format!("{:02}:{:02}:{:02}", h, m, sec)
            } else {
                format!("{:02}:{:02}", m, sec)
            }
        }
        _ => "N/A".to_string(),
    }
}

fn extract_ytdlp_error_line(raw_err: &str) -> String {
    let line = raw_err
        .lines()
        .rev()
        .find(|l| l.trim_start().starts_with("ERROR:"))
        .map(|l| l.trim_start().trim_start_matches("ERROR:").trim())
        .or_else(|| raw_err.lines().rev().find(|l| !l.trim().is_empty()).map(|l| l.trim()))
        .unwrap_or("Erreur inconnue");

    // Ne jamais exposer de chemins locaux complets dans les messages d'erreur
    if line.contains("cookies") && (line.contains(":\\") || line.contains('/')) {
        "Erreur lors de la lecture du fichier de session local.".to_string()
    } else {
        line.to_string()
    }
}

pub fn humanize_ytdlp_error(raw_err: &str) -> String {
    let lower = raw_err.to_lowercase();

    if lower.contains("page needs to be reloaded")
        || lower.contains("player response")
        || lower.contains("unable to extract")
        || lower.contains("nsig")
    {
        "[ACTION:RETRY] YouTube a renvoyé une réponse incomplète pour cette vidéo. Stellify a essayé plusieurs clients d'extraction ; réessayez dans quelques instants, ou mettez à jour le moteur (et installez Deno ou Node.js si ce n'est pas déjà fait).".into()
    } else if lower.contains("no supported javascript runtime")
        || lower.contains("js runtime")
        || lower.contains("no JS runtime")
    {
        "[ACTION:SETTINGS] Aucun runtime JavaScript détecté : YouTube fonctionne en mode dégradé. Installez Deno (recommandé) ou Node.js puis relancez le téléchargement.".into()
    } else if lower.contains("not a bot") || lower.contains("confirm you're not a bot") {
        "[ACTION:SETTINGS] YouTube demande une vérification anti-bot. Importez votre propre fichier cookies.txt local dans Paramètres (ou mettez à jour le moteur yt-dlp).".into()
    } else if lower.contains("private video")
        || lower.contains("sign in to confirm your age")
        || lower.contains("members-only")
        || lower.contains("login required")
    {
        "[ACTION:SETTINGS] Vidéo privée, réservée aux membres ou soumise à une limite d'âge. Importez votre fichier cookies.txt dans Paramètres.".into()
    } else if lower.contains("could not copy") && lower.contains("cookie")
        || lower.contains("failed to decrypt")
        || lower.contains("dpapi")
    {
        "[ACTION:SETTINGS] Windows bloque l'accès direct aux cookies du navigateur. Passez le mode cookies sur « Aucun » ou importez un fichier cookies.txt dans Paramètres.".into()
    } else if lower.contains("http error 403") || lower.contains("403: forbidden") {
        "[ACTION:RETRY] Accès refusé temporairement par le serveur (403). Réessayez avec un autre client d'extraction ; si le problème persiste, mettez à jour le moteur ou importez un fichier cookies.txt dans Paramètres.".into()
    } else if lower.contains("http error 429") || lower.contains("too many requests") {
        "Trop de requêtes envoyées à la plateforme (429). Patientez quelques minutes avant de réessayer.".into()
    } else if lower.contains("requested format is not available") {
        "[ACTION:AUTO_QUALITY] La qualité ou le format choisi n'existe pas pour cette vidéo. Cliquez sur « Qualité Auto » pour relancer.".into()
    } else if lower.contains("video unavailable") || lower.contains("has been removed") {
        "Cette vidéo n'est plus disponible ou a été supprimée par son auteur.".into()
    } else if lower.contains("not a valid url") || lower.contains("unsupported url") {
        "Ce lien ne semble pas valide ou provient d'un site non pris en charge.".into()
    } else if lower.contains("getaddrinfo")
        || lower.contains("timed out")
        || lower.contains("network is unreachable")
        || lower.contains("unable to download webpage")
        || lower.contains("connection reset")
        || lower.contains("eof occurred in violation of protocol")
    {
        "Coupure ou instabilité réseau détectée. Vérifiez votre connexion Internet puis cliquez sur Réessayer.".into()
    } else if lower.contains("copyright") {
        "Téléchargement impossible : cette vidéo est bloquée pour des raisons de droits d'auteur.".into()
    } else if lower.contains("no space left") {
        "Espace disque insuffisant dans le dossier de destination choisi.".into()
    } else if lower.contains("ffmpeg") {
        "Erreur d'assemblage FFmpeg (image + son). Essayez le conteneur MP4 ou MKV dans les options.".into()
    } else {
        let detail = extract_ytdlp_error_line(raw_err);
        format!("Échec yt-dlp : {}", detail)
    }
}

pub fn cleanup_partial_files(dir: &str) {
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                if name.ends_with(".part") || name.ends_with(".ytdl") || name.contains(".temp.") {
                    let _ = fs::remove_file(path);
                }
            }
        }
    }
}
