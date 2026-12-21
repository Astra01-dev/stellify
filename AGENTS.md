# AGENTS.md — Stellify (Tauri v2 + Rust + SvelteKit + Astro)

## 1. Économie de tokens — protocole strict

### Ordre de lecture obligatoire (1 → 2 → 3)

1. **Graphe local** — `.memory/graph/code-graph.md` (+ `code-graph.json`) : modules, dépendances, nombre de lignes. Régénéré par `pnpm memory:sync` (ou `pnpm graph:update`).
2. **Fiche Obsidian ciblée** — `.memory/obsidian/00-Index-Stellify.md`, puis la fiche du domaine (01 moteur, 02 front, 03 release, 04 pièges, 05 workflow mémoire).
3. **Code, en dernier** — uniquement les plages de lignes utiles (`read` avec `offset`/`limit`, `grep` ciblé, `git diff`).

- **Interdit** : lire un fichier de plus de **250 lignes** en entier sans ciblage préalable par le graphe ou un `grep` ; injecter un log brut non tronqué (> 20 lignes).
- **Interdit** : lire `node_modules/`, `src-tauri/target/`, `website/dist/`, `.svelte-kit/`, `pnpm-lock.yaml`.

### Budget de contexte par tâche

- Travailler par **diffs et extraits** (plages de lignes, `git diff`, `grep -n`), jamais par fichiers entiers.
- Résumer chaque fichier touché en **≤ 5 puces factuelles** ; ne pas paraphraser le code.
- **Réutiliser les sorties déjà obtenues dans le tour** : pas de second `read`/`grep` identique, pas de re-génération d'un même rapport.
- Une fiche Obsidian = **≤ 15 lignes** factuelles, sans prompt recopié ni bloc de log.

### Hygiène des sorties

- Aucun dump d'arborescence de `node_modules/`, `target/`, `dist/`, `.git/`.
- Pas de répétition du prompt utilisateur ni de longs blocs de logs dans les notes Obsidian.
- Sorties shell filtrées (`Select-String`, `--quiet`, `head`/`Select-Object -First`) et tronquées.

## 2. Workflow mémoire (exécutable)

- `pnpm memory:sync` — régénère `.memory/graph/` (Graphify si présent, sinon générateur léger) puis met à jour le journal `.memory/obsidian/99-Sync-Log.md` et le bloc `memory-sync` de `00-Index-Stellify.md`. Les notes manuscrites ne sont jamais écrasées ; l'écriture est idempotente (aucune écriture si l'empreinte n'a pas changé).
- `pnpm memory:check` — garde-fous : pas d'artefacts lourds, de cookies ni de secrets dans `.memory/`, `.memory/graph|cache` non versionnés, cohérence `AGENTS.md` ↔ index Obsidian ↔ `package.json`.
- `pnpm hooks:install` — installe `.githooks/post-commit` et `core.hooksPath`. Le hook lance `memory-sync --light` en arrière-plan **seulement** si `src/`, `src-tauri/src/`, `website/src/` ou `scripts/` changent ; toujours non bloquant. Retrait : `pnpm hooks:install --uninstall`.
- CI : `.github/workflows/memory-check.yml` exécute `node scripts/memory-sync.mjs --check` ; la release (`release.yml` + `pnpm release:preflight`) appelle aussi `pnpm memory:check`.

## 3. Architecture du projet (Carte rapide)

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
- **Outillage (`scripts/`) :** `fetch-sidecars.mjs`, `ytdlp-smoke.mjs`, `release-sync.mjs`, `update-graph.mjs`, `memory-sync.mjs`, `install-hooks.mjs`.
- **Mémoire locale (`.memory/`) :** `obsidian/` (fiches versionnées), `graph/` (index généré, ignoré par Git), `cache/` (artefacts temporaires, ignoré).
- **Hook Git (`.githooks/`) :** `post-commit` versionné, activé par `pnpm hooks:install`.

## 4. Règles strictes du dépôt

- **Package manager :** utiliser exclusivement `pnpm` (jamais `npm` ni `yarn`).
- **UI / Dialogs :** interdiction stricte d'utiliser `window.alert()` ou `window.confirm()`. Utiliser uniquement des modales ou notifications toast custom.
- **Git & Gros binaires :** ne jamais commiter de fichiers `.exe`, `.msi`, `src-tauri/binaries/*.exe`, `src-tauri/target/`, `website/dist/` ou `*cookies*.txt`. Les installeurs sont hébergés sur GitHub Releases (`Astra01-dev/stellify`).
- **Workflow Git :** toute modification passe par une branche dédiée (`fix/...` ou `feat/...`), validation (`cargo check`, `cargo test`, `pnpm check`), puis merge dans `main`.
- **Mémoire :** toute modification structurelle met à jour la fiche Obsidian concernée (≤ 15 lignes) ; `pnpm memory:sync` avant commit si imports/modules changent.
- **Ressources machine :** limiter le parallélisme Cargo (`-j 2`) lors des vérifications locales pour préserver la RAM (8 Go LPDDR5).

## 5. Commandes de vérification standards

- Backend Rust : `cargo check --manifest-path src-tauri/Cargo.toml -j 2` et `cargo test --manifest-path src-tauri/Cargo.toml -j 2`
- Frontend Svelte : `pnpm check`
- Graphe de code local : `pnpm graph:update` (hook post-commit : `pnpm hooks:install`)
- Mémoire / vault : `pnpm memory:sync` puis `pnpm memory:check`
- Smoke-test YouTube : `node scripts/ytdlp-smoke.mjs`
- Release & Site : `pnpm release:sync` puis `pnpm website:build`

## 6. Token Hygiene Checklist (avant de répondre)

- [ ] Lecture faite dans l'ordre : graphe → fiche ciblée → plages de lignes ?
- [ ] Aucun fichier > 250 lignes lu en entier sans ciblage ?
- [ ] Sorties shell/grep filtrées, logs tronqués, aucun dump `node_modules`/`target`/`dist` ?
- [ ] Résumé par fichier ≤ 5 puces, sorties du tour réutilisées (pas de re-lecture) ?
- [ ] Fiche Obsidian mise à jour (≤ 15 lignes) et `pnpm memory:sync` lancé si imports/modules touchés ?
