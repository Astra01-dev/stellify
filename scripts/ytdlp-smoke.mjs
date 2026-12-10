#!/usr/bin/env node
/**
 * Smoke-test de l'extraction yt-dlp : chaque profil YouTube doit produire une
 * sortie exploitable. À lancer avant une release pour détecter une régression
 * des clients YouTube (le comportement change souvent côté Google).
 *
 *   node scripts/ytdlp-smoke.mjs [--video <id|url>] [--all] [--verbose]
 *
 * Sans `--all`, le script s'arrête au premier profil qui fonctionne.
 * Code de sortie 1 si aucun profil ne fonctionne.
 */
import fs from 'node:fs';
import path from 'node:path';
import { execFileSync, spawn } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const argv = process.argv.slice(2);
const ALL = argv.includes('--all');
const VERBOSE = argv.includes('--verbose');

function argValue(flag) {
  const index = argv.indexOf(flag);
  return index >= 0 ? argv[index + 1] : undefined;
}

const video = argValue('--video') || process.env.SMOKE_VIDEO_ID || 'mXL0la2yYrY';
const url = video.startsWith('http') ? video : `https://www.youtube.com/watch?v=${video}`;
const TIMEOUT_MS = Number(process.env.SMOKE_TIMEOUT_MS || 120_000);

const PROFILES = [
  { label: 'client par défaut', extractor: null, cookies: true },
  { label: 'visionos/tv_samsung/android/ios', extractor: 'youtube:player_client=visionos,tv_samsung,android,ios', cookies: true },
  { label: 'android/ios sans cookies', extractor: 'youtube:player_client=android,ios', cookies: false },
  { label: 'tv_simply/android sans cookies', extractor: 'youtube:player_client=tv_simply,android', cookies: false }
];

function detectTriple() {
  try {
    const raw = execFileSync('rustc', ['-vV'], { encoding: 'utf8' });
    const match = raw.match(/^host:\s*(\S+)$/m);
    if (match) return match[1];
  } catch {}
  return process.platform === 'win32' ? 'x86_64-pc-windows-msvc' : 'x86_64-unknown-linux-gnu';
}

function findBinary() {
  const triple = detectTriple();
  const exe = triple.includes('windows') ? '.exe' : '';
  const candidates = [
    path.join(ROOT, 'src-tauri', 'binaries', `yt-dlp-${triple}${exe}`),
    path.join(ROOT, 'src-tauri', 'target', 'debug', `yt-dlp${exe}`),
    path.join(ROOT, 'src-tauri', 'target', 'release', `yt-dlp${exe}`)
  ];
  for (const candidate of candidates) {
    if (fs.existsSync(candidate)) return candidate;
  }
  const pathVar = process.env.PATH || '';
  for (const dir of pathVar.split(path.delimiter)) {
    const candidate = path.join(dir, `yt-dlp${exe}`);
    if (fs.existsSync(candidate)) return candidate;
  }
  return null;
}

function findJsRuntime(binaryPath) {
  const exe = process.platform === 'win32' ? '.exe' : '';
  const triple = detectTriple();
  const dirs = [path.dirname(binaryPath)];
  const pathVar = process.env.PATH || '';
  dirs.push(...pathVar.split(path.delimiter));
  if (process.platform === 'win32') {
    if (process.env.LOCALAPPDATA) dirs.push(path.join(process.env.LOCALAPPDATA, 'Programs', 'deno'));
    dirs.push('C:\\Program Files\\nodejs');
  }
  for (const kind of ['deno', 'node']) {
    for (const dir of dirs) {
      if (!dir) continue;
      const candidates = [
        path.join(dir, `${kind}${exe}`),
        path.join(dir, `${kind}-${triple}${exe}`)
      ];
      for (const candidate of candidates) {
        if (fs.existsSync(candidate)) return { kind, path: candidate };
      }
    }
  }
  return null;
}

function runProfile(binary, runtime, profile) {
  return new Promise((resolve) => {
    const args = [
      '--simulate',
      '--no-playlist',
      '--extractor-retries',
      '2',
      '-f',
      'bv*+ba/b',
      '--print',
      '%(id)s|%(title)s|%(duration)s'
    ];
    if (runtime) args.push('--js-runtimes', `${runtime.kind}:${runtime.path}`);
    if (profile.extractor) args.push('--extractor-args', profile.extractor);
    args.push(url);

    const child = spawn(binary, args, { windowsHide: true });
    let stdout = '';
    let stderr = '';
    let finished = false;

    const timer = setTimeout(() => {
      if (finished) return;
      finished = true;
      child.kill();
      resolve({ ok: false, reason: `timeout ${TIMEOUT_MS} ms`, stdout, stderr });
    }, TIMEOUT_MS);

    child.stdout.on('data', (chunk) => (stdout += chunk.toString()));
    child.stderr.on('data', (chunk) => (stderr += chunk.toString()));
    child.on('error', (err) => {
      if (finished) return;
      finished = true;
      clearTimeout(timer);
      resolve({ ok: false, reason: err.message, stdout, stderr });
    });
    child.on('close', (code) => {
      if (finished) return;
      finished = true;
      clearTimeout(timer);
      const ok = code === 0 && stdout.trim().length > 0;
      resolve({ ok, reason: ok ? 'ok' : `code ${code}`, stdout, stderr });
    });
  });
}

function lastErrorLine(stderr) {
  const lines = stderr.split(/\r?\n/).filter(Boolean);
  const error = [...lines].reverse().find((line) => /error/i.test(line));
  return (error || lines[lines.length - 1] || '').trim();
}

async function main() {
  const binary = findBinary();
  if (!binary) {
    console.error('✖ yt-dlp introuvable. Lancez « pnpm sidecars:fetch ».');
    process.exit(1);
  }
  const runtime = findJsRuntime(binary);
  console.log(`[smoke] binaire   : ${binary}`);
  console.log(`[smoke] runtime JS: ${runtime ? `${runtime.kind} (${runtime.path})` : 'absent'}`);
  console.log(`[smoke] vidéo     : ${url}\n`);

  let successes = 0;
  for (const profile of PROFILES) {
    const started = Date.now();
    const result = await runProfile(binary, runtime, profile);
    const duration = ((Date.now() - started) / 1000).toFixed(1);
    if (result.ok) {
      successes += 1;
      console.log(`✔ ${profile.label} (${duration}s) → ${result.stdout.trim().split(/\r?\n/).pop()}`);
      if (!ALL) break;
    } else {
      console.log(`✖ ${profile.label} (${duration}s) → ${lastErrorLine(result.stderr)}`);
      if (VERBOSE) console.log(result.stderr.trim().split(/\r?\n/).slice(-8).join('\n'));
    }
  }

  if (successes === 0) {
    console.error('\n✖ Aucun profil d’extraction ne fonctionne. Mettez à jour yt-dlp (pnpm sidecars:fetch --force).');
    process.exit(1);
  }
  console.log(`\n✔ ${successes}/${PROFILES.length} profil(s) fonctionnel(s).`);
}

main().catch((err) => {
  console.error(err?.stack || String(err));
  process.exit(1);
});
