# Stellify

Application desktop lÃ©gÃ¨re et rapide de tÃ©lÃ©chargement et d'extraction mÃ©dia multi-plateforme (YouTube, TikTok, X/Twitter, Instagram, SoundCloud, Twitch, etc.), propulsÃ©e par **Tauri v2**, **Rust**, **Svelte** et **yt-dlp / FFmpeg**.

## FonctionnalitÃ©s principales

- **Moteur parallÃ¨le Ã  5 slots :** Jusqu'Ã  5 tÃ©lÃ©chargements simultanÃ©s avec reprise automatique, limitation de bande passante, pause/reprise instantanÃ©e et nettoyage des fichiers incomplets.
- **PrÃ©rÃ©glages rapides (1 clic) :** Musique/Podcast (MP3 320k), Mobile/WhatsApp (MP4 720p H.264), Montage/Archive (MKV 1080p AV1/VP9 + sous-titres) et Ã‰co Data.
- **Import par lot & Playlists :** Collage multi-URL, import de fichiers `.txt`, inspection de playlists avec sÃ©lection individuelle et crÃ©ation automatique de sous-dossiers.
- **Audio & Ã‰dition :** Extraction MP3, M4A, FLAC, WAV, OPUS (128kâ€“320k), pochettes et mÃ©tadonnÃ©es intÃ©grÃ©es, sous-titres FR/EN, SponsorBlock, dÃ©coupage temporel prÃ©cis et chapitres.
- **Interface Catppuccin :** 4 thÃ¨mes natifs (Latte, FrappÃ©, Macchiato, Mocha), barre de titre sur mesure, lecteur mÃ©dia intÃ©grÃ©, historique local, zone de notification Windows (System Tray) et mise Ã  jour intÃ©grÃ©e de `yt-dlp`.
- **Extraction YouTube rÃ©siliente :** runtime JavaScript embarquÃ© (Deno), repli automatique sur plusieurs clients d'extraction (`visionos`, `tv_samsung`, `android`, `ios`) et messages d'erreur actionnables.

## DÃ©veloppement & Build

Les binaires `yt-dlp`, `FFmpeg` et `Deno` ne sont pas versionnÃ©s (trop volumineux pour GitHub).
Ils sont rÃ©cupÃ©rÃ©s dans `src-tauri/binaries/` avec le suffixe du target triple exigÃ© par Tauri :

```bash
pnpm install
pnpm sidecars:fetch      # yt-dlp + FFmpeg + Deno (copie locale ou tÃ©lÃ©chargement)
pnpm sidecars:check      # vÃ©rifie la prÃ©sence et les empreintes SHA-256
pnpm smoke:ytdlp         # valide les profils d'extraction YouTube
pnpm tauri dev
pnpm tauri build
```

`sidecars.lock.json` fige les URL et les empreintes SHA-256 : au premier fetch, une empreinte manquante est calculÃ©e puis persistÃ©e. Ne committez jamais les `.exe` (`src-tauri/binaries/*.exe` est ignorÃ©).

## Publier une release

1. Bump la version dans `package.json`, `src-tauri/Cargo.toml` et `src-tauri/tauri.conf.json` (elles doivent rester identiques).
2. `pnpm release:preflight` (sidecars, types, smoke-test).
3. `pnpm tauri build` puis `pnpm release:sync --highlights "â€¦|â€¦"` pour rÃ©gÃ©nÃ©rer `website/src/data/release.json`.
4. `pnpm website:build`, commit, tag `vX.Y.Z`, puis pousser : le workflow `.github/workflows/release.yml` publie l'installeur sur GitHub Releases.

Le workflow vÃ©rifie que le tag correspond Ã  la version, rÃ©cupÃ¨re les sidecars, build la bundle Windows et attache le `.exe`/`.msi` Ã  la release.

## Diagnostic moteur

RÃ©glages â†’ Â« Diagnostic moteur Â» affiche les versions de yt-dlp, FFmpeg et du runtime JavaScript, la source du binaire (sidecar ou PATH) et permet de copier un rapport sans cookies.
