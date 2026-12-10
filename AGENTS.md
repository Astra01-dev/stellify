# AGENTS.md — Stellify (Tauri v2 + Rust + SvelteKit + Astro)

## 1. Philosophie d'économie de tokens (Graphify + Obsidian First)

- **Avant toute exploration globale (`grep`/`glob` massif) :** consulte en priorité le graphe de code local (`.memory/graph/code-graph.md`, régénéré par `pnpm graph:update`) et les fiches d'architecture du vault Obsidian (`.memory/obsidian/`, entrée `00-Index-Stellify.md`).
- **Lectures ciblées uniquement :** lis uniquement les fichiers et plages de lignes identifiés par le graphe d'appel/dépendances. Ne lis jamais un dossier entier ou les fichiers générés (`src-tauri/target/`, `website/dist/`, `node_modules/`, `pnpm-lock.yaml`).
- **Capitalisation post-tâche :** après tout correctif ou ajout structurel, mets à jour la fiche Obsidian correspondante (≤ 15 lignes, factuelle) et régénère le graphe léger si les imports/modules ont changé.

## 2. Architecture du projet (Carte rapide)

- **Frontend App (`src/`) :** SvelteKit + TypeScript + Tailwind/CSS custom (`src/styles/app.css`, `src/themes.css`).
  - Composants clés : `DownloadForm.svelte`, `QueueList.svelte`, `HistoryView.svelte`, `SettingsView.svelte`, `MediaModal.svelte`, `Titlebar.svelte`.
  - État global : `src/lib/stores/appState.ts`, types dans `src/lib/types.ts`.
- **Backend Desktop (`src-tauri/src/`) :** Rust + Tauri v2.
  - `engine.rs` : détection runtime JS (`deno`/`node`), localisation `ffmpeg`, résolution moteur (`sidecar` / `PATH`), profils clients YouTube et heuristiques retry.
  - `commands/download.rs` : construction des arguments `yt-dlp`, boucle `run_attempt` multi-profils, gestion de la file et annulation.
  - `commands/inspect.rs` : extraction de métadonnées/miniatures alignée sur `engine.rs`.
  - `commands/system.rs` : rapport diagnostic moteur (`get_engine_report`), mise à jour sidecar sécurisée (`update_ytdlp_binary`).
  - `utils.rs` : `humanize_ytdlp_error` (`[ACTION:RETRY]`, `[ACTION:SETTINGS]`, etc.).
- **Site Vitrine (`website/`) :** Astro statique (thème Catppuccin Macchiato).
  - Données de release : `website/src/data/release.json` synchronisé via `scripts/release-sync.mjs`.
- **Outillage (`scripts/`) :** `fetch-sidecars.mjs`, `ytdlp-smoke.mjs`, `release-sync.mjs`, `update-graph.mjs`.
- **Mémoire locale (`.memory/`) :** `obsidian/` (fiches versionnées), `graph/` (index généré, ignoré par Git), `cache/` (artefacts temporaires, ignoré).

## 3. Règles strictes du dépôt

- **Package manager :** utiliser exclusivement `pnpm` (jamais `npm` ni `yarn`).
- **UI / Dialogs :** interdiction stricte d'utiliser `window.alert()` ou `window.confirm()`. Utiliser uniquement des modales ou notifications toast custom.
- **Git & Gros binaires :** ne jamais commiter de fichiers `.exe`, `.msi`, `src-tauri/binaries/*.exe`, `src-tauri/target/`, `website/dist/` ou `*cookies*.txt`. Les installeurs sont hébergés sur GitHub Releases (`Astra01-dev/stellify`).
- **Workflow Git :** toute modification passe par une branche dédiée (`fix/...` ou `feat/...`), validation (`cargo check`, `cargo test`, `pnpm check`), puis merge dans `main`.
- **Ressources machine :** limiter le parallélisme Cargo (`-j 2`) lors des vérifications locales pour préserver la RAM (8 Go LPDDR5).

## 4. Commandes de vérification standards

- Backend Rust : `cargo check --manifest-path src-tauri/Cargo.toml -j 2` et `cargo test --manifest-path src-tauri/Cargo.toml -j 2`
- Frontend Svelte : `pnpm check`
- Graphe de code local : `pnpm graph:update` (hook post-commit : `pnpm graph:hook`)
- Smoke-test YouTube : `node scripts/ytdlp-smoke.mjs`
- Release & Site : `pnpm release:sync` puis `pnpm website:build`
