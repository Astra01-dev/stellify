#!/usr/bin/env node
/**
 * Synchronise la mémoire locale de Stellify : graphe de code + vault Obsidian.
 *
 *   pnpm memory:sync                 # graphe + journal de synchro + bloc d'index
 *   pnpm memory:sync --quiet         # silencieux
 *   pnpm memory:sync --light         # mode hook Git (silencieux, jamais bloquant)
 *   pnpm memory:sync --no-graph      # journal seul
 *   pnpm memory:check                # garde-fous (CI / local), code de sortie 1 si échec
 *
 * Le graphe est délégué à `scripts/update-graph.mjs` (Graphify si présent, sinon
 * générateur léger). Le vault est mis à jour de deux façons, sans jamais écraser
 * une note manuscrite :
 *   - `.memory/obsidian/99-Sync-Log.md` : fichier entièrement généré (marqueur
 *     `<!-- memory-sync:generated -->`, ignoré s'il ne porte pas ce marqueur) ;
 *   - bloc délimité `<!-- memory-sync:start --> … <!-- memory-sync:end -->` dans
 *     `00-Index-Stellify.md` (le reste du fichier est laissé intact).
 *
 * L'écriture est idempotente : si l'empreinte (liste des fichiers suivis + HEAD)
 * n'a pas changé, rien n'est réécrit et `git status` reste propre.
 */
import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const MEMORY_DIR = path.join(ROOT, '.memory');
const GRAPH_DIR = path.join(MEMORY_DIR, 'graph');
const OBSIDIAN_DIR = path.join(MEMORY_DIR, 'obsidian');
const INDEX_FILE = path.join(OBSIDIAN_DIR, '00-Index-Stellify.md');
const SYNC_LOG = path.join(OBSIDIAN_DIR, '99-Sync-Log.md');
const AGENTS_FILE = path.join(ROOT, 'AGENTS.md');
const PKG_FILE = path.join(ROOT, 'package.json');
const HOOK_FILE = path.join(ROOT, '.githooks', 'post-commit');

const WATCHED_PREFIXES = ['src/', 'src-tauri/src/', 'website/src/', 'scripts/'];
const FICHE_BY_PREFIX = [
  ['src-tauri/src/', '01-Architecture-Engine-YTDLP'],
  ['src/', '02-Frontend-SvelteKit-UI'],
  ['website/', '03-Pipeline-Release-Astro'],
  ['scripts/', '05-Workflow-Memoire-Tokens']
];

const LOG_MARKER = '<!-- memory-sync:generated -->';
const BLOCK_START = '<!-- memory-sync:start -->';
const BLOCK_END = '<!-- memory-sync:end -->';

const argv = process.argv.slice(2);
const LIGHT = argv.includes('--light');
const QUIET = argv.includes('--quiet') || LIGHT;
const CHECK = argv.includes('--check');
const NO_GRAPH = argv.includes('--no-graph');

const say = (message) => {
  if (!QUIET) console.log(`[memory] ${message}`);
};

/* ------------------------------------------------------------------ git ---- */

function git(args) {
  const result = spawnSync('git', args, {
    cwd: ROOT,
    encoding: 'utf8',
    windowsHide: true
  });
  if (result.error || result.status !== 0) return null;
  return result.stdout;
}

/**
 * Fichiers suivis modifies : l'arbre de travail s'il contient des changements
 * suivis (avant commit), sinon le dernier commit (`post-commit` sur arbre propre).
 * Les deux vues coincident apres commit, l'empreinte reste donc stable.
 */
function changedFiles() {
  const kept = (list) =>
    [...new Set(list)]
      .filter((file) => WATCHED_PREFIXES.some((prefix) => file.startsWith(prefix)))
      .sort();

  const working = [];
  const status = git(['status', '--porcelain=v1', '--untracked-files=all']);
  if (status) {
    for (const line of status.split(/\r?\n/)) {
      if (!line.trim()) continue;
      let file = line.slice(3).trim();
      if (file.includes(' -> ')) file = file.split(' -> ').pop();
      file = file.replace(/^"|"$/g, '').split(path.sep).join('/');
      working.push(file);
    }
  }
  const fromWorking = kept(working);
  if (fromWorking.length > 0) return fromWorking;

  const committed = [];
  const head = git([
    'diff-tree',
    '--no-commit-id',
    '--name-only',
    '-r',
    '-m',
    '--first-parent',
    'HEAD'
  ]);
  if (head) {
    for (const line of head.split(/\r?\n/)) {
      if (line.trim()) committed.push(line.trim());
    }
  }
  return kept(committed);
}

/** Empreinte stable : uniquement la liste des fichiers suivis (indépendante du HEAD). */
const fingerprintOf = (files) =>
  crypto.createHash('sha256').update(`${files.join('\n')}\n`).digest('hex').slice(0, 12);

/* ---------------------------------------------------------------- graphe ---- */

function updateGraph() {
  if (NO_GRAPH) return;
  const script = path.join(ROOT, 'scripts', 'update-graph.mjs');
  if (!fs.existsSync(script)) {
    say('scripts/update-graph.mjs absent : graphe non régénéré (non bloquant).');
    return;
  }
  const result = spawnSync(process.execPath, [script, '--quiet'], {
    cwd: ROOT,
    encoding: 'utf8',
    windowsHide: true,
    timeout: 180_000
  });
  if (result.error || result.status !== 0) {
    say('graphe non régénéré (non bloquant).');
    return;
  }
  say('graphe régénéré → .memory/graph/');
}

/* ------------------------------------------------------------------ vault ---- */

function readSyncLog() {
  try {
    const text = fs.readFileSync(SYNC_LOG, 'utf8');
    return text.startsWith(LOG_MARKER) ? text : null;
  } catch {
    return null;
  }
}

function storedFingerprint(text) {
  if (!text) return null;
  const match = text.match(/Empreinte : `([^`]+)`/);
  return match ? match[1] : null;
}

function ficheFor(file) {
  const entry = FICHE_BY_PREFIX.find(([prefix]) => file.startsWith(prefix));
  return entry ? entry[1] : null;
}

function renderSyncLog({ files, stamp, fingerprint }) {
  const lines = [
    LOG_MARKER,
    '# 99 · Journal de synchronisation mémoire',
    '',
    '> Fichier généré par `pnpm memory:sync` — ne pas éditer à la main.',
    '',
    `- Dernière synchronisation : \`${stamp}\``,
    `- Empreinte : \`${fingerprint}\``,
    `- Fichiers suivis modifiés : **${files.length}**`,
    ''
  ];

  if (files.length === 0) {
    lines.push(
      'Aucun fichier de `src/`, `src-tauri/src/`, `website/src/` ou `scripts/` modifié.'
    );
  } else {
    lines.push('## Fichiers modifiés', '');
    for (const file of files.slice(0, 40)) {
      const fiche = ficheFor(file);
      lines.push(`- \`${file}\`${fiche ? ` → [[${fiche}]]` : ''}`);
    }
    if (files.length > 40) lines.push(`- … et ${files.length - 40} autre(s)`);
  }

  lines.push(
    '',
    '## Rappels',
    '- Ordre de lecture : `.memory/graph/code-graph.md` → fiche ciblée → plages de lignes.',
    '- Ne pas coller de logs bruts ni de prompts dans les fiches manuscrites.'
  );
  return `${lines.join('\n').trimEnd()}\n`;
}

function updateIndexBlock({ files, stamp, fingerprint }) {
  if (!fs.existsSync(INDEX_FILE)) {
    say('00-Index-Stellify.md absent : bloc d’index non mis à jour.');
    return;
  }
  const current = fs.readFileSync(INDEX_FILE, 'utf8');
  const block = [
    BLOCK_START,
    `- **Synchro mémoire** : \`${stamp}\` · ${files.length} fichier(s) suivi(s) modifié(s) · empreinte \`${fingerprint}\` · détail dans [[99-Sync-Log]]`,
    BLOCK_END
  ].join('\n');

  const pattern = new RegExp(
    `${BLOCK_START.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}[\\s\\S]*?${BLOCK_END.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}`
  );

  const next = pattern.test(current)
    ? current.replace(pattern, block)
    : `${current.trimEnd()}\n\n${block}\n`;

  if (next === current) return;
  fs.writeFileSync(INDEX_FILE, next, 'utf8');
  say('bloc de synchronisation mis à jour dans 00-Index-Stellify.md');
}

function sync() {
  fs.mkdirSync(OBSIDIAN_DIR, { recursive: true });

  updateGraph();

  const files = changedFiles();
  const fingerprint = fingerprintOf(files);

  const previous = readSyncLog();
  if (storedFingerprint(previous) === fingerprint) {
    say(`journal déjà à jour (${files.length} fichier(s), empreinte ${fingerprint})`);
    return;
  }

  const stamp = new Date().toISOString();
  fs.writeFileSync(SYNC_LOG, renderSyncLog({ files, stamp, fingerprint }), 'utf8');
  say(`journal mis à jour : ${files.length} fichier(s) → .memory/obsidian/99-Sync-Log.md`);

  updateIndexBlock({ files, stamp, fingerprint });
}

/* ------------------------------------------------------------------ check ---- */

const HEAVY_EXTENSIONS = new Set([
  '.exe', '.msi', '.dll', '.so', '.dylib', '.pdb', '.node', '.wasm',
  '.zip', '.7z', '.tar', '.gz', '.bz2', '.xz', '.bin', '.iso', '.dmg'
]);
const TEXT_EXTENSIONS = new Set([
  '.md', '.json', '.mjs', '.js', '.ts', '.yml', '.yaml', '.txt', '.csv', '.html'
]);
const MAX_MEMORY_FILE_BYTES = 512 * 1024;

const SECRET_PATTERNS = [
  [/gh[pousr]_[A-Za-z0-9]{20,}/, 'jeton GitHub'],
  [/-----BEGIN [A-Z ]*PRIVATE KEY-----/, 'clé privée'],
  [/^#\s*Netscape HTTP Cookie File/m, 'fichier de cookies Netscape'],
  [/\b(?:api[_-]?key|secret|password|passwd|token)\b\s*[:=]\s*['"][^'"\s]{12,}['"]/i, 'secret en clair']
];

const AGENTS_REQUIRED = [
  '.memory/graph',
  '00-Index-Stellify.md',
  'Ordre de lecture',
  'memory:sync',
  'memory:check',
  'hooks:install',
  'Token Hygiene Checklist'
];

function walkAll(dir, out = []) {
  if (!fs.existsSync(dir)) return out;
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) walkAll(full, out);
    else if (entry.isFile()) out.push(full);
  }
  return out;
}

const relFromRoot = (file) => path.relative(ROOT, file).split(path.sep).join('/');

function checkMemoryHygiene(fail) {
  if (!fs.existsSync(MEMORY_DIR)) {
    fail('.memory/ est absent (vault Obsidian manquant).');
    return;
  }

  for (const file of walkAll(MEMORY_DIR)) {
    const name = relFromRoot(file);
    const { size } = fs.statSync(file);
    const ext = path.extname(file).toLowerCase();

    if (HEAVY_EXTENSIONS.has(ext)) fail(`artefact lourd interdit dans .memory/ : ${name}`);
    if (size > MAX_MEMORY_FILE_BYTES) {
      fail(`fichier trop volumineux (${Math.round(size / 1024)} Ko) : ${name}`);
    }
    if (/cookie/i.test(path.basename(file))) fail(`fichier de cookies interdit : ${name}`);
    if (!TEXT_EXTENSIONS.has(ext) || size > 200 * 1024) continue;

    const text = fs.readFileSync(file, 'utf8');
    for (const [pattern, label] of SECRET_PATTERNS) {
      if (pattern.test(text)) fail(`${label} détecté dans ${name}`);
    }
  }

  const tracked = git(['ls-files', '--', '.memory/graph', '.memory/cache']);
  if (tracked === null) {
    fail('git indisponible : impossible de vérifier les répertoires générés.');
  } else if (tracked.trim()) {
    const list = tracked.trim().split(/\r?\n/).slice(0, 5).join(', ');
    fail(`.memory/graph/ ou .memory/cache/ versionné(s) par erreur : ${list}`);
  }
}

function checkAgents(fail) {
  let text;
  try {
    text = fs.readFileSync(AGENTS_FILE, 'utf8');
  } catch {
    fail('AGENTS.md introuvable.');
    return;
  }
  for (const needle of AGENTS_REQUIRED) {
    if (!text.includes(needle)) fail(`AGENTS.md ne mentionne pas « ${needle} ».`);
  }
  if (!text.includes('250 lignes')) fail('AGENTS.md : règle des 250 lignes absente.');
}

function checkPackage(fail) {
  let pkg;
  try {
    pkg = JSON.parse(fs.readFileSync(PKG_FILE, 'utf8'));
  } catch {
    fail('package.json illisible.');
    return;
  }
  const scripts = pkg.scripts || {};
  for (const name of ['memory:sync', 'memory:check', 'hooks:install', 'graph:update']) {
    if (!scripts[name]) fail(`package.json : script « ${name} » manquant.`);
  }
  if (scripts['memory:sync'] && !scripts['memory:sync'].includes('memory-sync.mjs')) {
    fail('package.json : memory:sync ne pointe pas vers scripts/memory-sync.mjs.');
  }
}

function checkIndex(fail) {
  let text;
  try {
    text = fs.readFileSync(INDEX_FILE, 'utf8');
  } catch {
    fail('.memory/obsidian/00-Index-Stellify.md introuvable.');
    return;
  }
  if (!text.includes(BLOCK_START) || !text.includes(BLOCK_END)) {
    fail('00-Index-Stellify.md : bloc memory-sync absent (pnpm memory:sync).');
  }
  if (!text.includes('.memory/graph/code-graph.md')) {
    fail('00-Index-Stellify.md : ne renvoie pas vers .memory/graph/code-graph.md.');
  }

  const fiches = fs
    .readdirSync(OBSIDIAN_DIR)
    .filter((name) => /^\d{2}-.+\.md$/.test(name))
    .filter((name) => name !== '00-Index-Stellify.md' && !name.startsWith('99-'));

  for (const fiche of fiches) {
    const link = `[[${fiche.replace(/\.md$/, '')}]]`;
    if (!text.includes(link)) fail(`00-Index-Stellify.md : fiche non référencée ${link}.`);
  }
}

function checkHook(fail) {
  if (!fs.existsSync(HOOK_FILE)) {
    fail('.githooks/post-commit absent (pnpm hooks:install).');
    return;
  }
  const text = fs.readFileSync(HOOK_FILE, 'utf8');
  if (!text.includes('memory-sync.mjs')) fail('.githooks/post-commit ne lance pas memory-sync.');
  if (!/src-tauri\/src\//.test(text)) fail('.githooks/post-commit : filtre de chemins absent.');
}

function runChecks() {
  const errors = [];
  const fail = (message) => errors.push(message);

  checkMemoryHygiene(fail);
  checkAgents(fail);
  checkPackage(fail);
  checkIndex(fail);
  checkHook(fail);

  if (errors.length > 0) {
    for (const error of errors) console.error(`✗ ${error}`);
    console.error(`[memory] ${errors.length} problème(s) détecté(s).`);
    return 1;
  }

  const count = walkAll(MEMORY_DIR).length;
  console.log(`[memory] contrôles OK (${count} fichier(s) dans .memory/, index + AGENTS cohérents).`);
  return 0;
}

/* ------------------------------------------------------------------ main ---- */

if (CHECK) {
  process.exit(runChecks());
}

if (!fs.existsSync(path.join(ROOT, '.git'))) {
  say('pas de dépôt Git : journal basé sur le système de fichiers uniquement.');
}

sync();
