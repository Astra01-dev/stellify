# Stellify

Application desktop légère et rapide de téléchargement et d'extraction média multi-plateforme (YouTube, TikTok, X/Twitter, Instagram, SoundCloud, Twitch, etc.), propulsée par **Tauri v2**, **Rust**, **Svelte** et **yt-dlp / FFmpeg**.

## Fonctionnalités principales

- **Moteur parallèle à 5 slots :** Jusqu'à 5 téléchargements simultanés avec reprise automatique, limitation de bande passante, pause/reprise instantanée et nettoyage des fichiers incomplets.
- **Préréglages rapides (1 clic) :** Musique/Podcast (MP3 320k), Mobile/WhatsApp (MP4 720p H.264), Montage/Archive (MKV 1080p AV1/VP9 + sous-titres) et Éco Data.
- **Import par lot & Playlists :** Collage multi-URL, import de fichiers `.txt`, inspection de playlists avec sélection individuelle et création automatique de sous-dossiers.
- **Audio & Édition :** Extraction MP3, M4A, FLAC, WAV, OPUS (128k–320k), pochettes et métadonnées intégrées, sous-titres FR/EN, SponsorBlock, découpage temporel précis et chapitres.
- **Interface Catppuccin :** 4 thèmes natifs (Latte, Frappé, Macchiato, Mocha), barre de titre sur mesure, lecteur média intégré, historique local, zone de notification Windows (System Tray) et mise à jour intégrée de `yt-dlp`.

## Développement & Build

```bash
pnpm install
pnpm tauri dev
pnpm tauri build
```
