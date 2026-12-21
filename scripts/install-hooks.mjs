#!/usr/bin/env node
/**
 * Installe le hook Git `post-commit` de Stellify dans `.githooks/` (versionné)
 * et pointe `core.hooksPath` dessus.
 *
 *   pnpm hooks:install               # installe le hook (idempotent)
 *   pnpm hooks:install --uninstall   # retire le hook et rend .git/hooks à Git
 *
 * Le hook est non bloquant : il lance `memory-sync --light` en arrière-plan,
 * uniquement si le commit touche `src/`, `src-tauri/src/`, `website/src/` ou
 * `scripts/`, et renvoie toujours 0.
 */
import fs from 'node:fs';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const HOOKS_DIR = path.join(ROOT, '.githooks');
const HOOK_PATH = path.join(HOOKS_DIR, 'post-commit');
const LEGACY_HOOK = path.join(ROOT, '.git', 'hooks', 'post-commit');
const UNINSTALL = process.argv.includes('--uninstall');

const log = (message) => console.log(`[hooks] ${message}`);

function git(args) {
  const result = spawnSync('git', args, { cwd: ROOT, encoding: 'utf8', windowsHide: true });
  if (result.error || result.status !== 0) return null;
  return result.stdout;
}

const HOOK_SOURCE = `#!/bin/sh
# Stellify — hook post-commit (non bloquant).
# Régénère la mémoire locale (.memory/) si du code suivi a changé.
# Installé par \`pnpm hooks:install\` ; retirer avec \`pnpm hooks:install --uninstall\`.

changed=$(git diff-tree --no-commit-id --name-only -r -m --first-parent HEAD 2>/dev/null)

if printf '%s\\n' "$changed" | grep -Eq '^(src/|src-tauri/src/|website/src/|scripts/)'; then
  (node scripts/memory-sync.mjs --light --quiet >/dev/null 2>&1 &)
fi

exit 0
`;

function uninstall() {
  if (fs.existsSync(HOOK_PATH)) {
    fs.rmSync(HOOK_PATH);
    log('.githooks/post-commit supprimé.');
  }
  if (git(['config', '--get', 'core.hooksPath'])) {
    git(['config', '--unset', 'core.hooksPath']);
    log('core.hooksPath réinitialisé.');
  }
  if (fs.existsSync(HOOKS_DIR) && fs.readdirSync(HOOKS_DIR).length === 0) {
    fs.rmdirSync(HOOKS_DIR);
  }
  log('hooks mémoire désinstallés.');
}

function install() {
  if (!fs.existsSync(path.join(ROOT, '.git'))) {
    log('pas de dépôt Git ici : hook non installé.');
    process.exitCode = 1;
    return;
  }

  fs.mkdirSync(HOOKS_DIR, { recursive: true });
  fs.writeFileSync(HOOK_PATH, HOOK_SOURCE, { encoding: 'utf8', mode: 0o755 });
  try {
    fs.chmodSync(HOOK_PATH, 0o755);
  } catch {
    /* Windows : le bit exécutable est géré par Git. */
  }
  log('hook écrit : .githooks/post-commit');

  if (git(['config', 'core.hooksPath', '.githooks']) === null) {
    log('échec de `git config core.hooksPath .githooks`.');
    process.exitCode = 1;
    return;
  }
  log('core.hooksPath = .githooks');

  // L'ancien hook généré par update-graph.mjs ferait doublon.
  if (fs.existsSync(LEGACY_HOOK)) {
    const legacy = fs.readFileSync(LEGACY_HOOK, 'utf8');
    if (legacy.includes('update-graph.mjs')) {
      fs.rmSync(LEGACY_HOOK);
      log('ancien .git/hooks/post-commit (update-graph) retiré.');
    } else {
      log('hook étranger conservé dans .git/hooks/ (ignoré grâce à core.hooksPath).');
    }
  }

  log('installation terminée — vérifier avec `git status -s` après un commit.');
}

if (UNINSTALL) uninstall();
else install();
