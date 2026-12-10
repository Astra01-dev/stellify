$script = @'
import fs from 'node:fs';

const ICON_TERMS = {
  sparkle: ['sparkles', 'sparkle', 'star', 'magic', 'wand'],
  download: ['download', 'arrow-down', 'cloud-download'],
  history: ['history', 'clock', 'time', 'rotate-ccw'],
  settings: ['settings', 'gear', 'cog', 'sliders'],
  music: ['music', 'headphones', 'audio', 'disc'],
  mobile: ['smartphone', 'mobile', 'phone'],
  film: ['film', 'video', 'clapperboard', 'movie'],
  bolt: ['zap', 'bolt', 'flash', 'lightning'],
  link: ['link', 'globe', 'external-link'],
  layers: ['layers', 'list', 'stack', 'copy-plus'],
  eye: ['eye', 'preview', 'scan'],
  image: ['image', 'photo', 'picture'],
  folder: ['folder', 'folder-open'],
  scissors: ['scissors', 'cut', 'crop'],
  play: ['play', 'play-circle'],
  pause: ['pause', 'pause-circle'],
  trash: ['trash', 'trash-2', 'delete'],
  check: ['check', 'check-circle'],
  refresh: ['refresh-cw', 'refresh', 'rotate-cw', 'sync'],
  copy: ['copy', 'clipboard', 'files'],
  search: ['search', 'magnifier'],
  moon: ['moon', 'power'],
  palette: ['palette', 'paintbrush', 'brush'],
  close: ['x', 'close', 'cancel'],
  minimize: ['minus', 'minimize'],
  maximize: ['square', 'maximize', 'maximize-2'],
  alert: ['alert-circle', 'alert-triangle', 'info']
};

function cleanSvg(raw) {
  const match = raw.match(/<svg[\s\S]*?<\/svg>/i);
  if (!match) return null;
  return match[0]
    .replace(/\s(width|height)="[^"]*"/gi, '')
    .replace(/<svg/i, '<svg width="100%" height="100%"')
    .trim();
}

async function run() {
  const base = 'https://dooicons.vercel.app';
  const index = await (await fetch(`${base}/icons.json`)).json();
  console.log(`✔ Index Dooicons chargé (${index.length} icônes)`);

  const resolved = {};

  for (const [key, terms] of Object.entries(ICON_TERMS)) {
    let chosen = null;

    for (const term of terms) {
      chosen = index.find((i) => i.name === term);
      if (chosen) break;
    }
    if (!chosen) {
      for (const term of terms) {
        chosen = index.find((i) => i.name.includes(term));
        if (chosen) break;
      }
    }

    if (!chosen) {
      console.warn(`⚠ Aucune icône trouvée pour ${key}`);
      continue;
    }

    const style = chosen.styles?.includes('stroke') ? 'stroke' : chosen.styles?.[0] || 'stroke';
    const svgUrl = `${base}/svg/${style}/${chosen.name}.svg`;
    const res = await fetch(svgUrl);
    if (!res.ok) {
      console.warn(`⚠ Échec HTTP ${res.status} pour ${svgUrl}`);
      continue;
    }

    const svg = cleanSvg(await res.text());
    if (svg) {
      resolved[key] = svg;
      console.log(`  • ${key} -> ${chosen.name} (${style})`);
    }
  }

  fs.writeFileSync(
    'src/lib/icons.ts',
    `export const DOOICONS = ${JSON.stringify(resolved, null, 2)} as const;\n\nexport type DooiconName = keyof typeof DOOICONS;\n`,
    'utf8'
  );
  console.log(`\n🎉 ${Object.keys(resolved).length} icônes Dooicons enregistrées dans src/lib/icons.ts !`);
}

run();
'@

Set-Content -Path "fetch-dooicons.mjs" -Value $script -Encoding UTF8
node fetch-dooicons.mjs
Remove-Item fetch-dooicons.mjs -ErrorAction SilentlyContinue

# Corriger le padding-left de l'input avec icône (écrasé par la règle input[type='text'] plus bas)
$appFile = "src\App.svelte"
$appContent = Get-Content $appFile -Raw
$appContent = $appContent -replace '\.input-with-icon input \{\s*padding-left: 36px;\s*\}', '.input-with-icon input[type=''text''] { padding-left: 38px; }'
Set-Content -Path $appFile -Value $appContent -NoNewline -Encoding UTF8

git add src/lib/icons.ts src/App.svelte
git commit -m "fix(ui): chargement des icones SVG authentiques depuis dooicons.vercel.app"
