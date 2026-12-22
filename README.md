# Stellify

Application desktop légère et rapide de téléchargement et d'extraction média multi-plateforme (YouTube, TikTok, X/Twitter, Instagram, SoundCloud, Twitch, etc.), propulsée par **Tauri v2**, **Rust**, **Svelte** et **yt-dlp / FFmpeg**.

## Fonctionnalités principales

- **Moteur parallèle à 5 slots :** Jusqu'à 5 téléchargements simultanés avec reprise automatique, limitation de bande passante, pause/reprise instantanée et nettoyage des fichiers incomplets.
- **Préréglages rapides (1 clic) :** Musique/Podcast (MP3 320k), Mobile/WhatsApp (MP4 720p H.264), Montage/Archive (MKV 1080p AV1/VP9 + sous-titres) et Éco Data.
- **Import par lot & Playlists :** Collage multi-URL, import de fichiers `.txt`, inspection de playlists avec sélection individuelle et création automatique de sous-dossiers.
- **Audio & Édition :** Extraction MP3, M4A, FLAC, WAV, OPUS (128k–320k), pochettes et métadonnées intégrées, sous-titres FR/EN, SponsorBlock, découpage temporel précis et chapitres.
- **Interface Catppuccin :** 4 thèmes natifs (Latte, Frappé, Macchiato, Mocha), barre de titre sur mesure, lecteur média intégré, historique local, zone de notification Windows (System Tray) et mise à jour intégrée de `yt-dlp`.
- **Extraction YouTube résiliente :** runtime JavaScript embarqué (Deno), repli automatique sur plusieurs clients d'extraction (`visionos`, `tv_samsung`, `android`, `ios`) et messages d'erreur actionnables.

## Développement & Build

Les binaires `yt-dlp`, `FFmpeg` et `Deno` ne sont pas versionnés (trop volumineux pour GitHub).
Ils sont récupérés dans `src-tauri/binaries/` avec le suffixe du target triple exigé par Tauri :

```bash
pnpm install
pnpm sidecars:fetch      # yt-dlp + FFmpeg + Deno (copie locale ou téléchargement)
pnpm sidecars:check      # vérifie la présence et les empreintes SHA-256
pnpm smoke:ytdlp         # valide les profils d'extraction YouTube
pnpm tauri dev
pnpm tauri build
```

`sidecars.lock.json` fige les URL et les empreintes SHA-256 : au premier fetch, une empreinte manquante est calculée puis persistée. Ne committez jamais les `.exe` (`src-tauri/binaries/*.exe` est ignoré).

## Publier une release

1. Bump la version dans `package.json`, `src-tauri/Cargo.toml` et `src-tauri/tauri.conf.json` (elles doivent rester identiques).
2. `pnpm release:preflight` (sidecars, types, smoke-test).
3. `pnpm tauri build` puis `pnpm release:sync --highlights "…|…"` pour régénérer `website/src/data/release.json`.
4. `pnpm website:build`, commit, tag `vX.Y.Z`, puis pousser : le workflow `.github/workflows/release.yml` publie l'installeur sur GitHub Releases.

Le workflow vérifie que le tag correspond à la version, récupère les sidecars, build la bundle Windows et attache le `.exe`/`.msi` à la release.

## Diagnostic moteur

Réglages → « Diagnostic moteur » affiche les versions de yt-dlp, FFmpeg et du runtime JavaScript, la source du binaire (sidecar ou PATH) et permet de copier un rapport sans cookies.
