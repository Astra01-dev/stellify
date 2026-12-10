import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';

const ROOT = process.cwd();
const TAURI_CONF = path.join(ROOT, 'src-tauri', 'tauri.conf.json');
const BUNDLE_DIR = path.join(ROOT, 'src-tauri', 'target', 'release', 'bundle');
const RELEASES_DIR = path.join(ROOT, 'website', 'public', 'releases');
const RELEASE_JSON = path.join(ROOT, 'website', 'src', 'data', 'release.json');
const SRC_LOGO = path.join(ROOT, 'static', 'images', 'app-icon.png');
const DEST_LOGO = path.join(ROOT, 'website', 'public', 'images', 'app-icon.png');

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

const conf = JSON.parse(fs.readFileSync(TAURI_CONF, 'utf8'));
const version = conf.version || '0.1.0';
const installer = findInstallerFile(BUNDLE_DIR);

if (!installer) {
  console.error('✖ Aucun installeur (.exe ou .msi) trouvé dans src-tauri/target/release/bundle.');
  process.exit(1);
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

const stats = fs.statSync(destBinary);
const sizeMB = `${(stats.size / (1024 * 1024)).toFixed(1)} Mo`;
const sha256 = computeSha256(destBinary);
const today = new Date().toISOString().slice(0, 10);

const currentData = fs.existsSync(RELEASE_JSON)
  ? JSON.parse(fs.readFileSync(RELEASE_JSON, 'utf8'))
  : { appName: 'Stellify', tagline: '', changelog: [] };

const customNote = process.argv.slice(2).join(' ').trim();
const existingIndex = currentData.changelog.findIndex((c) => c.version === version);
const newEntry = {
  version,
  date: today,
  title: customNote || (version === '0.1.0' ? 'Première release officielle de Stellify' : `Mise à jour Stellify v${version}`),
  highlights:
    existingIndex >= 0
      ? currentData.changelog[existingIndex].highlights
      : [
          customNote || 'Améliorations de performance, stabilité et compatibilité des extracteurs.',
          'Binaire Windows signé et vérifié via empreinte SHA-256.'
        ]
};

if (existingIndex >= 0) {
  currentData.changelog[existingIndex] = { ...currentData.changelog[existingIndex], date: today };
} else {
  currentData.changelog.unshift(newEntry);
}

const githubReleaseUrl = process.env.GITHUB_RELEASE_URL || currentData.githubReleaseUrl || `https://github.com/Astra01-dev/stellify/releases/download/v${version}/${cleanFileName}`;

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
console.log('✔ Métadonnées mises à jour dans website/src/data/release.json');
