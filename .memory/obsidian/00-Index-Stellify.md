# 00 · Index Stellify

Carte d'entrée pour agents IA. **Ordre de lecture obligatoire** : `.memory/graph/code-graph.md`
(`pnpm memory:sync`) → fiche ciblée ci-dessous → plages de lignes utiles dans le code.

<!-- memory-sync:start -->
- **Synchro mémoire** : `2026-12-21T14:47:51.491Z` · 5 fichier(s) suivi(s) modifié(s) · empreinte `85b35b374f56` · détail dans [[99-Sync-Log]]
<!-- memory-sync:end -->

## Fiches
- [[01-Architecture-Engine-YTDLP]] · moteur yt-dlp, profils YouTube, erreurs `[ACTION:RETRY]`
- [[02-Frontend-SvelteKit-UI]] · `DownloadForm` → `appState` → `QueueList`, modales, thèmes
- [[03-Pipeline-Release-Astro]] · sidecars, `release-sync`, `release.json`, GitHub Releases, site
- [[04-Decisions-et-Pieges]] · leçons apprises et pièges connus
- [[05-Workflow-Memoire-Tokens]] · ordre de lecture, budget de contexte, scripts `memory:*`, hook, CI
- [[99-Sync-Log]] · journal généré des fichiers modifiés (ne pas éditer à la main)

## Protocole tokens (résumé)
- Jamais de fichier > 250 lignes en entier : cibler via le graphe puis `offset`/`limit`.
- Résumés ≤ 5 puces par fichier, fiches ≤ 15 lignes, aucun log/prompt recopié.
- `pnpm memory:sync` puis `pnpm memory:check` avant commit touchant `.memory/`, `AGENTS.md` ou `scripts/`.

## Carte rapide
- **Rust** `src-tauri/src/` : `lib.rs` (modules, commandes), `engine.rs`, `commands/{download,inspect,system}.rs`, `utils.rs`, `state.rs`, `process.rs`, `models.rs`.
- **Svelte** `src/` : `App.svelte`, `lib/components/{DownloadForm,QueueList,HistoryView,SettingsView,MediaModal,Titlebar}.svelte`, `lib/stores/appState.ts`, `lib/types.ts`.
- **Scripts** `scripts/` : `fetch-sidecars.mjs`, `ytdlp-smoke.mjs`, `release-sync.mjs`, `update-graph.mjs`, `memory-sync.mjs`, `install-hooks.mjs`.
- **Commandes** : `pnpm check`, `pnpm memory:sync`, `pnpm memory:check`, `pnpm hooks:install`, `pnpm smoke:ytdlp`, `pnpm release:sync`, `pnpm website:build`, `cargo check -j 2`.
