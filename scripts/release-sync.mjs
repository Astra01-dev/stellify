import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const TAURI_CONF = path.join(ROOT, 'src-tauri', 'tauri.conf.json');
const PACKAGE_JSON = path.join(ROOT, 'package.json');
const CARGO_TOML = path.join(ROOT, 'src-tauri', 'Cargo.toml');
const BUNDLE_DIR = path.join(ROOT, 'src-tauri', 'target', 'release', 'bundle');
const RELEASES_DIR = path.join(ROOT, 'website', 'public', 'releases');
const RELEASE_JSON = path.join(ROOT, 'website', 'src', 'data', 'release.json');
const SRC_LOGO = path.join(ROOT, 'static', 'images', 'app-icon.png');
const DEST_LOGO = path.join(ROOT, 'website', 'public', 'images', 'app-icon.png');

const GITHUB_REPO = 'Astra01-dev/stellify';
const MIN_INSTALLER_BYTES = 20 * 1024 * 1024;

function fail(message) {
  console.error(`✖ ${message}`);
  process.exit(1);
}

function readJson(file) {
  return JSON.parse(fs.readFileSync(file, 'utf8'));
}

function cargoPackageVersion() {
  const raw = fs.readFileSync(CARGO_TOML, 'utf8');
  const packageSection = raw.split(/^\[package\]$/m)[1] || '';
  const match = packageSection.match(/^\s*version\s*=\s*"([^"]+)"/m);
  return match ? match[1] : null;
}

function findInstallerFile(dir) {
  if (!fs.existsSync(dir)) return null;
  const subDirs = ['nsis', 'msi'];
  for (const sub of subDirs) {
    const targetSub = path.join(dir, sub);
    if (!fs.existsSync(targetSub)) continue;
    const files = fs
      .readdirSync(targetSub)
      .filter((f) => f.endsWith('.exe') || f.endsWith('.msi'))
      .map((f) => {
        const full = path.join(targetSub, f);
        return { full, name: f, mtime: fs.statSync(full).mtimeMs };
      })
      .sort((a, b) => b.mtime - a.mtime);
    if (files.length > 0) return files[0];
  }
  return null;
}

function computeSha256(filePath) {
  const hash = crypto.createHash('sha256');
  hash.update(fs.readFileSync(filePath));
  return hash.digest('hex');
}

function assertVersionConsistency() {
  const confVersion = readJson(TAURI_CONF).version;
  const pkgVersion = readJson(PACKAGE_JSON).version;
  const rustVersion = cargoPackageVersion();

  if (!confVersion) fail('Version absente de src-tauri/tauri.conf.json');
  const mismatches = [];
  if (pkgVersion !== confVersion) mismatches.push(`package.json (${pkgVersion})`);
  if (rustVersion !== confVersion) mismatches.push(`Cargo.toml (${rustVersion})`);
  if (mismatches.length > 0) {
    fail(
      `Versions incohérentes : tauri.conf.json = ${confVersion}, mais ${mismatches.join(' et ')}. Alignez-les avant de publier.`
    );
  }
  return confVersion;
}

const version = assertVersionConsistency();
const installer = findInstallerFile(BUNDLE_DIR);

if (!installer) {
  fail('Aucun installeur (.exe ou .msi) trouvé dans src-tauri/target/release/bundle. Lancez « pnpm tauri build » d’abord.');
}

if (!installer.name.includes(`_${version}_`) && !installer.name.includes(`_${version}-`)) {
  fail(
    `L’installeur ${installer.name} ne correspond pas à la version ${version}. Reconstruisez l’application (pnpm tauri build) avant de synchroniser.`
  );
}

const stats = fs.statSync(installer.full);
if (stats.size < MIN_INSTALLER_BYTES) {
  fail(
    `Installeur suspect : ${(stats.size / 1024 / 1024).toFixed(1)} Mo (minimum attendu ${MIN_INSTALLER_BYTES / 1024 / 1024} Mo).`
  );
}

if (fs.existsSync(SRC_LOGO)) {
  fs.mkdirSync(path.dirname(DEST_LOGO), { recursive: true });
  fs.copyFileSync(SRC_LOGO, DEST_LOGO);
}

fs.mkdirSync(RELEASES_DIR, { recursive: true });
for (const oldFile of fs.readdirSync(RELEASES_DIR)) {
  if (oldFile.endsWith('.exe') || oldFile.endsWith('.msi')) {
    fs.unlinkSync(path.join(RELEASES_DIR, oldFile));
  }
}

const ext = path.extname(installer.name);
const cleanFileName = `Stellify_${version}_x64-setup${ext}`;
const destBinary = path.join(RELEASES_DIR, cleanFileName);
fs.copyFileSync(installer.full, destBinary);

const sizeMB = `${(stats.size / (1024 * 1024)).toFixed(1)} Mo`;
const sha256 = computeSha256(destBinary);
const today = new Date().toISOString().slice(0, 10);

const currentData = fs.existsSync(RELEASE_JSON)
  ? readJson(RELEASE_JSON)
  : { appName: 'Stellify', tagline: '', changelog: [] };

const cliArgs = process.argv.slice(2);
const highlightsFlagIndex = cliArgs.indexOf('--highlights');
const highlightsOverride =
  highlightsFlagIndex >= 0 ? cliArgs[highlightsFlagIndex + 1] || '' : '';
const customNote = cliArgs
  .filter((arg, index) => !arg.startsWith('--') && index !== highlightsFlagIndex + 1)
  .join(' ')
  .trim();
const highlightList = highlightsOverride
  ? highlightsOverride
      .split('|')
      .map((item) => item.trim())
      .filter(Boolean)
  : null;

const existingIndex = currentData.changelog.findIndex((c) => c.version === version);
const defaultHighlights = [
  'Améliorations de performance, stabilité et compatibilité des extracteurs.',
  'Binaire Windows vérifié via empreinte SHA-256.'
];

const newEntry = {
  version,
  date: today,
  title:
    customNote ||
    (version === '0.1.0'
      ? 'Première release officielle de Stellify'
      : `Mise à jour Stellify v${version}`),
  highlights: highlightList || defaultHighlights
};

if (existingIndex >= 0) {
  const previous = currentData.changelog[existingIndex];
  currentData.changelog[existingIndex] = {
    ...previous,
    date: today,
    title: customNote || previous.title,
    highlights: highlightList || previous.highlights
  };
} else {
  currentData.changelog.unshift(newEntry);
}

const githubReleaseUrl = `https://github.com/${GITHUB_REPO}/releases/download/v${version}/${cleanFileName}`;

const updatedRelease = {
  ...currentData,
  version,
  releaseDate: today,
  platform: 'Windows 10 / 11 (64-bit)',
  fileName: cleanFileName,
  downloadUrl: githubReleaseUrl,
  githubReleaseUrl,
  fileSizeMB: sizeMB,
  sha256
};

fs.writeFileSync(RELEASE_JSON, `${JSON.stringify(updatedRelease, null, 2)}\n`, 'utf8');
console.log(`✔ Release synchronisée : ${cleanFileName} (${sizeMB})`);
console.log(`✔ SHA-256 : ${sha256}`);
console.log(`✔ URL GitHub : ${githubReleaseUrl}`);
console.log('✔ Métadonnées mises à jour dans website/src/data/release.json');
