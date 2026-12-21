# 03 · Pipeline release & site Astro

Lié à [[00-Index-Stellify]] · voir aussi [[04-Decisions-et-Pieges]].

- `scripts/fetch-sidecars.mjs` + `sidecars.lock.json` : récupère/vérifie `yt-dlp`, `ffmpeg`, `deno` (SHA-256 du binaire extrait) dans `src-tauri/binaries/` (ignoré par Git) ; en CI, pas de repli sur les copies locales et empreintes obligatoires ; FFmpeg 9.1 épinglé sur la release GitHub `GyanD/codexffmpeg`.
- `scripts/ytdlp-smoke.mjs` : teste les profils d'extraction en `--simulate` avant release.
- `scripts/release-sync.mjs` : vérifie la cohérence des versions (`package.json`, `Cargo.toml`, `tauri.conf.json`), la taille et le SHA-256 de l'installeur, puis met à jour `website/src/data/release.json`.
- `website/` : Astro statique, `release.json` alimente le téléchargement et `ChangelogSection.astro`.
- `.github/workflows/release.yml` : sur tag `v*` (ou `workflow_dispatch` avec input `tag`), build Windows, vérification versions/sidecars/artefacts et upload de l'installeur sur GitHub Releases (`Astra01-dev/stellify`) ; actions Node 24 (checkout v7, setup-node v7, pnpm v6, gh-release v3).
- Ordre release : bump version → `pnpm release:preflight` → `pnpm tauri build` → `pnpm release:sync --highlights "…|…"` → `pnpm website:build`.
- Site : bloc don Wave dans `HeroDownload.astro`, footer TikTok/Portfolio/GitHub, grille 6 cartes dont Open-Source (`Astra01-dev/stellify`), surfaces unies sans néon ni dégradé, changelog via `release.json` (v0.1.4).
- Responsivité site : navbar sur une seule ligne (bouton « Télécharger » retiré, liens réduits ≤420 px) et grille hero `minmax(0, …)` + `min-width: 0` sur carte/empreinte ; testé sans débordement à 320, 375, 768 et 1280 px.
