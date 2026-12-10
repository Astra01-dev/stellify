# 04 · Décisions et pièges

Lié à [[00-Index-Stellify]] · complète [[01-Architecture-Engine-YTDLP]] et [[03-Pipeline-Release-Astro]].

- **YouTube** : éviter les clients `tv`/`tv_simply` (« The page needs to be reloaded ») et `web` (bug `new_player_ytcfg` sur yt-dlp 2026.12.06).
- **Runtime JS** : yt-dlp n'active automatiquement que Deno ; `node` doit être passé via `--js-runtimes node:<path>`. Sans runtime, compatibilité YouTube réduite.
- **Erreurs réessayables** : `page needs to be reloaded`, `player response`, `requested format is not available`, `http error 403`, `unable to extract`, `nsig`.
- **Gros binaires** : jamais `.exe`, `.msi`, `src-tauri/binaries/*.exe`, `target/`, `website/dist/`, `*cookies*.txt` dans Git.
- **Outils** : `pnpm` uniquement ; `cargo check/test -j 2` (8 Go de RAM).
- **UI** : modales/toasts custom, jamais `window.alert`/`window.confirm`. Liens externes (WhatsApp, Wave, réseaux) via `openUrl` de `tauri-plugin-opener` côté app.
- **Mémoire** : le graphe `.memory/graph/` est généré localement (non versionné) ; les fiches Obsidian sont versionnées.
