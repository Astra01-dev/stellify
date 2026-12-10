#!/usr/bin/env node
/**
 * Met à jour l'index de code local consommé par les agents
 * (`.memory/graph/`), avec Graphify si disponible et un générateur
 * léger intégré en repli.
 *
 *   pnpm graph:update            # génère .memory/graph/code-graph.{json,md}
 *   pnpm graph:update --quiet    # silencieux (utilisé par le hook Git)
 *   pnpm graph:hook              # installe .git/hooks/post-commit (non bloquant)
 *
 * Graphify est détecté via `graphify` / `graphifyy` dans le PATH. La commande
 * native est configurable : GRAPHIFY_CMD="graphify index src src-tauri/src".
 * Toute sortie Graphify est rangée dans `.memory/graph/graphify/` ; en cas
 * d'échec (binaire absent, arguments différents), on retombe simplement sur le
 * graphe léger, qui est toujours écrit.
 */
import fs from 'node:fs';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const OUT_DIR = path.join(ROOT, '.memory', 'graph');
const OUT_JSON = path.join(OUT_DIR, 'code-graph.json');
const OUT_MD = path.join(OUT_DIR, 'code-graph.md');
const HOOK_PATH = path.join(ROOT, '.git', 'hooks', 'post-commit');

const argv = process.argv.slice(2);
const QUIET = argv.includes('--quiet');
const INSTALL_HOOK = argv.includes('--install-hook');

const ROOTS = ['src', 'src-tauri/src'];
const EXCLUDED_DIRS = new Set([
  'node_modules',
  'target',
  'dist',
  'build',
  '.svelte-kit',
  '.git',
  '.memory'
]);
const CODE_EXTENSIONS = new Set(['.rs', '.ts', '.js', '.svelte', '.mjs']);
const RESOLVE_EXTENSIONS = ['.ts', '.js', '.svelte', '.mjs', '.rs'];

const log = (message) => {
  if (!QUIET) console.log(`[graph] ${message}`);
};

function walk(dir, files = []) {
  if (!fs.existsSync(dir)) return files;
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    if (entry.name.startsWith('.') && entry.name !== '.') continue;
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      if (!EXCLUDED_DIRS.has(entry.name)) walk(full, files);
    } else if (CODE_EXTENSIONS.has(path.extname(entry.name).toLowerCase())) {
      files.push(full);
    }
  }
  return files;
}

const rel = (file) => path.relative(ROOT, file).split(path.sep).join('/');

/** Identifiant de module Rust : `commands/download` pour commands/download.rs. */
function rustModuleId(file) {
  let id = rel(file).replace(/^src-tauri\/src\//, '').replace(/\.rs$/, '');
  if (id.endsWith('/mod')) id = id.slice(0, -4);
  return id;
}

/** Identifiant de module TS/Svelte : chemin relatif à la racine du dépôt. */
function tsModuleId(file) {
  return rel(file);
}

function fileKind(file) {
  const ext = path.extname(file).toLowerCase();
  if (ext === '.rs') return 'rust';
  if (ext === '.svelte') return 'svelte';
  return 'ts';
}

function lineCount(file) {
  try {
    return fs.readFileSync(file, 'utf8').split(/\r?\n/).length;
  } catch {
    return 0;
  }
}

function resolveTsImport(fromFile, specifier) {
  let base;
  if (specifier.startsWith('$lib/')) {
    base = path.join(ROOT, 'src', 'lib', specifier.slice('$lib/'.length));
  } else if (specifier.startsWith('.')) {
    base = path.resolve(path.dirname(fromFile), specifier);
  } else {
    return null; // dépendance externe (node_modules)
  }
  const candidates = [
    base,
    ...RESOLVE_EXTENSIONS.map((ext) => `${base}${ext}`),
    ...RESOLVE_EXTENSIONS.map((ext) => path.join(base, `index${ext}`))
  ];
  for (const candidate of candidates) {
    if (fs.existsSync(candidate) && fs.statSync(candidate).isFile()) return candidate;
  }
  return null;
}

function resolveRustModule(fromFile, name) {
  const dir = path.dirname(fromFile);
  const candidates = [
    path.join(dir, `${name}.rs`),
    path.join(dir, name, 'mod.rs')
  ];
  // Depuis un module `xxx.rs`, les sous-modules vivent dans xxx/.
  const stem = path.basename(fromFile, '.rs');
  if (stem !== 'mod' && stem !== 'lib' && stem !== 'main') {
    candidates.push(path.join(dir, stem, `${name}.rs`));
    candidates.push(path.join(dir, stem, name, 'mod.rs'));
  }
  for (const candidate of candidates) {
    if (fs.existsSync(candidate)) return candidate;
  }
  return null;
}

function parseRustEdges(file, byRustId) {
  const edges = [];
  const text = fs.readFileSync(file, 'utf8');
  const from = rustModuleId(file);

  for (const match of text.matchAll(/^\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+([A-Za-z_][A-Za-z0-9_]*)\s*;/gm)) {
    const targetFile = resolveRustModule(file, match[1]);
    if (targetFile) edges.push({ from, to: rustModuleId(targetFile), kind: 'mod' });
  }

  for (const match of text.matchAll(/^\s*(?:pub\s+)?use\s+(crate|super|self)::([A-Za-z_][A-Za-z0-9_]*)/gm)) {
    const [, prefix, name] = match;
    const target =
      prefix === 'crate'
        ? byRustId.get(name)
        : byRustId.get(path.posix.join(path.posix.dirname(from), name)) ||
          byRustId.get(path.posix.join(from, name));
    if (target) edges.push({ from, to: target, kind: prefix === 'crate' ? 'use-crate' : 'use-local' });
  }
  return edges;
}

function parseTsEdges(file) {
  const edges = [];
  const text = fs.readFileSync(file, 'utf8');
  const from = tsModuleId(file);
  const pattern = /(?:import|export)\s+(?:type\s+)?(?:[\s\S]*?\sfrom\s+)?['"]([^'"]+)['"]|import\(\s*['"]([^'"]+)['"]\s*\)/g;
  for (const match of text.matchAll(pattern)) {
    const specifier = match[1] || match[2];
    if (!specifier) continue;
    const targetFile = resolveTsImport(file, specifier);
    if (targetFile) {
      edges.push({ from, to: tsModuleId(targetFile), kind: 'import' });
    }
  }
  return edges;
}

function findGraphify() {
  const names = ['graphify', 'graphifyy'];
  const finder = process.platform === 'win32' ? 'where' : 'which';
  for (const name of names) {
    const result = spawnSync(finder, [name], { encoding: 'utf8', windowsHide: true });
    if (result.status === 0) {
      const first = (result.stdout || '').split(/\r?\n/).find((line) => line.trim());
      if (first) return first.trim();
    }
  }
  return null;
}

/** Exécution best-effort de Graphify : jamais bloquante pour le graphe léger. */
function tryGraphify() {
  const binary = process.env.GRAPHIFY_BIN || findGraphify();
  if (!binary) {
    log('Graphify absent : génération du graphe léger intégré.');
    return;
  }
  const command =
    process.env.GRAPHIFY_CMD ||
    `"${binary}" index src src-tauri/src --output .memory/graph/graphify`;
  log(`Graphify détecté : ${command}`);
  const result = spawnSync(command, {
    cwd: ROOT,
    shell: true,
    stdio: QUIET ? 'ignore' : 'inherit',
    timeout: 180_000,
    windowsHide: true
  });
  if (result.error || result.status !== 0) {
    log('Graphify n’a pas abouti : repli sur le graphe léger (non bloquant).');
  }
}

function buildGraph() {
  const files = ROOTS.flatMap((root) => walk(path.join(ROOT, root)));
  const rustFiles = files.filter((file) => file.endsWith('.rs'));
  const byRustId = new Map(rustFiles.map((file) => [rustModuleId(file), rustModuleId(file)]));

  const nodes = files.map((file) => ({
    id: file.endsWith('.rs') ? rustModuleId(file) : tsModuleId(file),
    path: rel(file),
    kind: fileKind(file),
    lines: lineCount(file)
  }));

  const edges = [];
  for (const file of files) {
    if (file.endsWith('.rs')) edges.push(...parseRustEdges(file, byRustId));
    else edges.push(...parseTsEdges(file));
  }

  const known = new Set(nodes.map((node) => node.id));
  const unique = new Map();
  for (const edge of edges) {
    if (!known.has(edge.from) || !known.has(edge.to)) continue;
    unique.set(`${edge.from}->${edge.to}:${edge.kind}`, edge);
  }

  const inDegree = new Map();
  for (const edge of unique.values()) {
    inDegree.set(edge.to, (inDegree.get(edge.to) || 0) + 1);
  }

  return {
    generatedAt: new Date().toISOString(),
    generator: 'scripts/update-graph.mjs',
    roots: ROOTS,
    stats: {
      files: nodes.length,
      edges: unique.size,
      rustFiles: nodes.filter((node) => node.kind === 'rust').length,
      frontendFiles: nodes.filter((node) => node.kind !== 'rust').length
    },
    nodes,
    edges: [...unique.values()].sort(
      (a, b) => a.from.localeCompare(b.from) || a.to.localeCompare(b.to)
    ),
    mostUsed: [...inDegree.entries()]
      .sort((a, b) => b[1] - a[1])
      .slice(0, 12)
      .map(([id, count]) => ({ id, importedBy: count }))
  };
}

function renderMarkdown(graph) {
  const lines = [];
  lines.push('# Graphe de code Stellify');
  lines.push('');
  lines.push(`> Généré le ${graph.generatedAt} par \`${graph.generator}\`.`);
  lines.push('> Index local, non versionné : régénérer avec `pnpm graph:update`.');
  lines.push('');
  lines.push('## Résumé');
  lines.push('');
  lines.push(`- Fichiers indexés : **${graph.stats.files}** (Rust : ${graph.stats.rustFiles}, frontend : ${graph.stats.frontendFiles})`);
  lines.push(`- Dépendances internes : **${graph.stats.edges}**`);
  lines.push('');

  lines.push('## Modules les plus réutilisés');
  lines.push('');
  for (const item of graph.mostUsed) {
    lines.push(`- \`${item.id}\` ← ${item.importedBy} import(s)`);
  }
  lines.push('');

  for (const [title, kind] of [['Backend Rust', 'rust'], ['Frontend SvelteKit', 'front']]) {
    lines.push(`## ${title}`);
    lines.push('');
    const nodes = graph.nodes
      .filter((node) => (kind === 'rust' ? node.kind === 'rust' : node.kind !== 'rust'))
      .sort((a, b) => a.path.localeCompare(b.path));
    for (const node of nodes) {
      lines.push(`### \`${node.path}\` (${node.lines} lignes)`);
      const deps = graph.edges.filter((edge) => edge.from === node.id);
      const usedBy = graph.edges.filter((edge) => edge.to === node.id);
      if (deps.length === 0 && usedBy.length === 0) {
        lines.push('- (isolé)');
      } else {
        for (const dep of deps) lines.push(`- → \`${dep.to}\` (${dep.kind})`);
        for (const usage of usedBy) lines.push(`- ← \`${usage.from}\` (${usage.kind})`);
      }
      lines.push('');
    }
  }
  return `${lines.join('\n').trimEnd()}\n`;
}

function installHook() {
  if (!fs.existsSync(path.join(ROOT, '.git'))) {
    log('Pas de dépôt Git : hook non installé.');
    return;
  }
  const hook = [
    '#!/bin/sh',
    '# Stellify : régénère le graphe local après commit (non bloquant).',
    'if git diff-tree --no-commit-id --name-only -r HEAD | grep -Eq "^(src/|src-tauri/src/)"; then',
    '  (node scripts/update-graph.mjs --quiet >/dev/null 2>&1 &)',
    'fi',
    'exit 0',
    ''
  ].join('\n');

  if (fs.existsSync(HOOK_PATH)) {
    const current = fs.readFileSync(HOOK_PATH, 'utf8');
    if (!current.includes('update-graph.mjs')) {
      log('Hook post-commit déjà présent et étranger : non modifié.');
      return;
    }
  }
  fs.mkdirSync(path.dirname(HOOK_PATH), { recursive: true });
  fs.writeFileSync(HOOK_PATH, hook, { mode: 0o755 });
  log('Hook Git post-commit installé (non bloquant).');
}

function main() {
  if (INSTALL_HOOK) installHook();
  tryGraphify();

  const graph = buildGraph();
  fs.mkdirSync(OUT_DIR, { recursive: true });
  fs.writeFileSync(OUT_JSON, `${JSON.stringify(graph)}\n`, 'utf8');
  fs.writeFileSync(OUT_MD, renderMarkdown(graph), 'utf8');

  const sizeKb = (fs.statSync(OUT_JSON).size + fs.statSync(OUT_MD).size) / 1024;
  log(
    `Graphe prêt : ${graph.stats.files} fichiers, ${graph.stats.edges} arêtes (${sizeKb.toFixed(1)} Ko) → .memory/graph/`
  );
}

main();
