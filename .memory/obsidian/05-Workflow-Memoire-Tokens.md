# 05 · Workflow mémoire & tokens

Lié à [[00-Index-Stellify]] · journal généré : [[99-Sync-Log]]

- **Ordre de lecture** : `.memory/graph/code-graph.md` → fiche ciblée → plages de lignes (`offset`/`limit`). Jamais un fichier > 250 lignes en entier sans ciblage.
- **Commandes** : `pnpm memory:sync` (graphe + journal), `pnpm memory:check` (garde-fous), `pnpm hooks:install` (hook `.githooks/post-commit`).
- **Hook** : post-commit, non bloquant, uniquement si `src/`, `src-tauri/src/`, `website/src/` ou `scripts/` changent (`memory-sync --light`).
- **CI** : `.github/workflows/memory-check.yml` → `node scripts/memory-sync.mjs --check` ; `release.yml` et `pnpm release:preflight` lancent aussi `pnpm memory:check`.
- **Généré vs manuel** : `99-Sync-Log.md` et le bloc `memory-sync` de l'index sont générés ; le reste du vault est manuscrit et jamais écrasé.
- **Idempotence** : pas de réécriture si l'empreinte (fichiers suivis + HEAD) est inchangée, donc `git status` reste propre.
