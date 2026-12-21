#!/usr/bin/env node
/**
 * Récupère et vérifie les binaires embarqués par Tauri (yt-dlp, FFmpeg, Deno).
 *
 * Tauri attend des sidecars suffixés par le target triple :
 *   src-tauri/binaries/<nom>-<triple>.exe
 *
 * Comportement :
 *  - `--check`       : vérifie uniquement la présence et les empreintes.
 *  - `--no-deno`     : exclut Deno du bundle (runtime JS absent).
 *  - `--force`       : re-télécharge même si le fichier existe.
 *  - sinon           : copie locale si possible (target/debug, app installée),
 *                      puis téléchargement sinon.
 *
 * Le fichier `sidecars.lock.json` fait foi pour les URL et les SHA-256. Une
 * empreinte `null` est calculée puis persistée au premier fetch (bootstrap).
 * Les .exe ne sont jamais versionnés : ils dépassent les limites GitHub.
 */
import crypto from 'node:crypto';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const LOCK_PATH = path.join(ROOT, 'sidecars.lock.json');
const BINARIES_DIR = path.join(ROOT, 'src-tauri', 'binaries');

const argv = process.argv.slice(2);
const CHECK_ONLY = argv.includes('--check');
const FORCE = argv.includes('--force');
const WITH_DENO = !argv.includes('--no-deno');
const IS_CI = process.env.CI === 'true';

function log(message) {
  console.log(`[sidecars] ${message}`);
}

function fail(message) {
  console.error(`[sidecars] ✖ ${message}`);
  process.exit(1);
}

function detectTargetTriple(lock) {
  if (lock.targetTriple && lock.targetTriple !== 'auto') return lock.targetTriple;
  try {
    const raw = execFileSync('rustc', ['-vV'], { encoding: 'utf8' });
    const match = raw.match(/^host:\s*(\S+)$/m);
    if (match) return match[1];
  } catch {
    // rustc absent : on retombe sur la plateforme courante.
  }
  if (process.platform === 'win32') return 'x86_64-pc-windows-msvc';
  if (process.platform === 'darwin') return 'aarch64-apple-darwin';
  return 'x86_64-unknown-linux-gnu';
}

function exeName(stem, triple) {
  const ext = triple.includes('windows') ? '.exe' : '';
  return `${stem}-${triple}${ext}`;
}

function sha256(buffer) {
  return crypto.createHash('sha256').update(buffer).digest('hex');
}

function localCandidates(stem) {
  const exe = `${stem}.exe`;
  const defaults = [
    path.join(ROOT, 'src-tauri', 'target', 'debug', exe),
    path.join(ROOT, 'src-tauri', 'target', 'release', exe)
  ];
  if (process.platform === 'win32' && process.env.LOCALAPPDATA) {
    defaults.push(path.join(process.env.LOCALAPPDATA, 'Stellify', exe));
  }
  return defaults;
}

async function download(url) {
  log(`Téléchargement ${url}`);
  const response = await fetch(url, { redirect: 'follow' });
  if (!response.ok) fail(`HTTP ${response.status} pour ${url}`);
  const buffer = Buffer.from(await response.arrayBuffer());
  if (buffer.length === 0) fail(`Réponse vide pour ${url}`);
  return buffer;
}

function extractFromZip(zipBuffer, memberName) {
  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), 'stellify-sidecar-'));
  const zipPath = path.join(tmpDir, 'archive.zip');
  fs.writeFileSync(zipPath, zipBuffer);
  try {
    execFileSync('tar', ['-xf', zipPath, '-C', tmpDir], { stdio: 'inherit' });
  } catch (err) {
    fail(`Extraction ZIP impossible (tar requis) : ${err.message}`);
  }
  const found = [];
  const walk = (dir) => {
    for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
      const full = path.join(dir, entry.name);
      if (entry.isDirectory()) walk(full);
      else if (entry.name.toLowerCase() === memberName.toLowerCase()) found.push(full);
    }
  };
  walk(tmpDir);
  if (found.length === 0) fail(`${memberName} introuvable dans l'archive`);
  const data = fs.readFileSync(found[0]);
  fs.rmSync(tmpDir, { recursive: true, force: true });
  return data;
}

async function main() {
  if (!fs.existsSync(LOCK_PATH)) fail('sidecars.lock.json introuvable');
  const lock = JSON.parse(fs.readFileSync(LOCK_PATH, 'utf8'));
  const triple = detectTargetTriple(lock);

  if (IS_CI) {
    const missing = Object.entries(lock.binaries)
      .filter(([stem, spec]) => (WITH_DENO || stem !== 'deno') && !spec.sha256)
      .map(([stem]) => stem);
    if (missing.length > 0) {
      fail(
        `Empreinte(s) SHA-256 absente(s) dans sidecars.lock.json pour la CI : ${missing.join(', ')}.`
      );
    }
  }

  fs.mkdirSync(BINARIES_DIR, { recursive: true });
  let changed = false;
  let failures = 0;

  for (const [stem, spec] of Object.entries(lock.binaries)) {
    if (stem === 'deno' && !WITH_DENO) {
      log('Deno ignoré (--no-deno)');
      continue;
    }

    const destination = path.join(BINARIES_DIR, exeName(stem, triple));
    const expected = spec.sha256 || null;
    let buffer = null;
    let source = null;

    if (fs.existsSync(destination) && !FORCE) {
      buffer = fs.readFileSync(destination);
      source = 'cache local';
    }

    if (!buffer && !CHECK_ONLY && !IS_CI) {
      for (const candidate of localCandidates(stem)) {
        if (fs.existsSync(candidate)) {
          buffer = fs.readFileSync(candidate);
          source = candidate;
          break;
        }
      }
    }

    if (!buffer && !CHECK_ONLY) {
      const downloaded = await download(spec.url);
      buffer =
        spec.kind === 'zip'
          ? extractFromZip(downloaded, spec.member || `${stem}.exe`)
          : downloaded;
      source = spec.url;
    }

    if (!buffer) {
      console.error(`[sidecars] ✖ ${stem} absent (${destination})`);
      failures += 1;
      continue;
    }

    const digest = sha256(buffer);
    if (!expected) {
      spec.sha256 = digest;
      changed = true;
      log(`Empreinte initiale enregistrée pour ${stem} : ${digest.slice(0, 16)}…`);
    } else if (expected !== digest) {
      console.error(
        `[sidecars] ✖ ${stem} : SHA-256 inattendu (attendu ${expected.slice(0, 16)}…, obtenu ${digest.slice(0, 16)}…).`
      );
      failures += 1;
      continue;
    }

    if (source !== 'cache local') {
      fs.writeFileSync(destination, buffer);
    }
    log(`${stem} ✔ ${path.basename(destination)} (${(buffer.length / 1024 / 1024).toFixed(1)} Mo, ${source})`);
  }

  if (changed) {
    fs.writeFileSync(LOCK_PATH, `${JSON.stringify(lock, null, 2)}\n`, 'utf8');
    log('sidecars.lock.json mis à jour avec les empreintes calculées.');
  }

  if (failures > 0) {
    fail(`${failures} binaire(s) manquant(s) ou invalide(s). Lancez « pnpm sidecars:fetch ».`);
  }
  log('Tous les sidecars sont prêts.');
}

main().catch((err) => fail(err?.stack || String(err)));
