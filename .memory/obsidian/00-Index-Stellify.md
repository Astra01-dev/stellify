# 00 · Index Stellify

Carte d'entrée pour agents IA. Consulter d'abord le graphe `.memory/graph/code-graph.md`
(`pnpm graph:update`) puis la fiche concernée ici.

## Fiches
- [[01-Architecture-Engine-YTDLP]] · moteur yt-dlp, profils YouTube, erreurs `[ACTION:RETRY]`
- [[02-Frontend-SvelteKit-UI]] · `DownloadForm` → `appState` → `QueueList`, modales, thèmes
- [[03-Pipeline-Release-Astro]] · sidecars, `release-sync`, `release.json`, GitHub Releases, site
- [[04-Decisions-et-Pieges]] · leçons apprises et pièges connus

## Carte rapide
- **Rust** `src-tauri/src/` : `lib.rs` (modules, commandes), `engine.rs`, `commands/{download,inspect,system}.rs`, `utils.rs`, `state.rs`, `process.rs`, `models.rs`.
- **Svelte** `src/` : `App.svelte`, `lib/components/{DownloadForm,QueueList,HistoryView,SettingsView,MediaModal,Titlebar}.svelte`, `lib/stores/appState.ts`, `lib/types.ts`.
- **Scripts** `scripts/` : `fetch-sidecars.mjs`, `ytdlp-smoke.mjs`, `release-sync.mjs`, `update-graph.mjs`.
- **Commandes** : `pnpm check`, `pnpm graph:update`, `pnpm smoke:ytdlp`, `pnpm release:sync`, `pnpm website:build`, `cargo check -j 2`.
