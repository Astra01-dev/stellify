# 02 · Frontend SvelteKit UI

Lié à [[00-Index-Stellify]] · voir aussi [[04-Decisions-et-Pieges]].

- Flux principal : `DownloadForm.svelte` (saisie, presets, options) → `src/lib/stores/appState.ts` (état global, `persistSettings`) → `QueueList.svelte` (progression, pause, annulation, erreurs actionnables).
- `QueueList.svelte` : barre dynamique ou indéterminée animée + spinner + taille téléchargée (`downloadedBytes`), statuts `merging`/`postprocessing`, badge sous-titres (`verified`/`missing`), `prefers-reduced-motion` respecté.
- `App.svelte` : orchestration, `handleRetryTask` / `dispatchSingleTask`, événements Tauri `task-update`.
- Types partagés : `src/lib/types.ts` (`DownloadTask`, `AppSettings`, payloads).
- Inspect/playlist : `inspect_url` côté Rust, sélection des entrées côté Svelte.
- Modales : `MediaModal.svelte` et composants custom ; **jamais** `window.alert()` ni `window.confirm()`.
- Thèmes : Catppuccin (`src/themes.ts`, `src/styles/app.css`), appliqué par `applyTheme`.
- Erreurs : `parseErrorAction` lit les préfixes `[ACTION:…]` renvoyés par Rust.
- Support & dons : `SettingsView.svelte` ouvre WhatsApp (`wa.me/221755296541`) avec le message + infos système (champ requis, icône `send`), et Wave (`pay.wave.com/…?amount=`) avec un montant libre via `openUrl` de `@tauri-apps/plugin-opener` (permission `opener:default`).
