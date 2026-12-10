<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { open } from '@tauri-apps/plugin-dialog';
  import { openUrl } from '@tauri-apps/plugin-opener';
  import { onMount } from 'svelte';
  import Icon from '../Icon.svelte';
  import {
    applyTheme,
    currentTheme,
    persistSettings,
    settings,
    showToast
  } from '../stores/appState';
  import { CATPPUCCIN_THEMES } from '../themes';

  interface EngineReport {
    engineSource: string;
    ytdlpVersion: string;
    ffmpegVersion: string;
    jsRuntime: string;
    appVersion: string;
    platform: string;
  }

  let isUpdatingEngine = false;
  let engineReport: EngineReport | null = null;
  let isRefreshingReport = false;
  let bugMessage = '';
  let donateAmount = 500;

  const WHATSAPP_BUG_URL = 'https://wa.me/221755296541';
  const WAVE_PAYMENT_URL = 'https://pay.wave.com/m/M_sn_l6G_O0KXAQHS/c/sn/';

  onMount(refreshEngineReport);

  function save() {
    persistSettings($settings);
  }

  async function refreshEngineReport() {
    isRefreshingReport = true;
    try {
      engineReport = await invoke<EngineReport>('get_engine_report');
    } catch {
      engineReport = null;
    } finally {
      isRefreshingReport = false;
    }
  }

  async function copyDiagnostic() {
    if (!engineReport) {
      showToast('Diagnostic indisponible pour le moment.', 'error');
      return;
    }
    const report = engineReport;
    const text = [
      `Stellify ${report.appVersion} — ${report.platform}`,
      `Moteur yt-dlp : ${report.ytdlpVersion}`,
      `Source du binaire : ${report.engineSource}`,
      `FFmpeg : ${report.ffmpegVersion}`,
      `Runtime JavaScript : ${report.jsRuntime}`
    ].join('\n');
    try {
      await navigator.clipboard.writeText(text);
      showToast('Diagnostic moteur copié (sans cookies).', 'success');
    } catch {
      showToast('Impossible de copier le diagnostic.', 'error');
    }
  }

  async function selectCookiesFile() {
    const selected = await open({
      multiple: false,
      filters: [{ name: 'Fichier cookies Netscape', extensions: ['txt'] }]
    });
    if (typeof selected === 'string') {
      persistSettings({ ...$settings, cookiesFilePath: selected, cookiesBrowser: 'none' });
      showToast('Fichier cookies.txt lié localement (aucune donnée envoyée en ligne).', 'success');
    }
  }

  function clearCookiesFile() {
    persistSettings({ ...$settings, cookiesFilePath: '' });
    showToast('Fichier cookies retiré (retour au mode public).', 'success');
  }

  async function handleUpdateYtdlp() {
    isUpdatingEngine = true;
    try {
      const res = await invoke<string>('update_ytdlp_binary');
      showToast(res, 'success');
      await refreshEngineReport();
    } catch (err) {
      showToast(String(err), 'error');
    } finally {
      isUpdatingEngine = false;
    }
  }

  function systemInfoLines(): string[] {
    const report = engineReport;
    return [
      `Stellify : ${report?.appVersion ?? 'inconnue'}`,
      `Plateforme : ${report?.platform ?? 'inconnue'}`,
      `yt-dlp : ${report?.ytdlpVersion ?? 'inconnu'}`,
      `FFmpeg : ${report?.ffmpegVersion ?? 'inconnu'}`,
      `Runtime JavaScript : ${report?.jsRuntime ?? 'inconnu'}`,
      `Moteur : ${report?.engineSource ?? 'inconnu'}`
    ];
  }

  async function reportBug() {
    const message = bugMessage.trim();
    if (!message) {
      showToast('Décrivez le bug avant de l’envoyer.', 'error');
      return;
    }
    const text = [
      'Bonjour, je signale un bug sur Stellify.',
      '',
      message,
      '',
      '--- Informations système ---',
      ...systemInfoLines()
    ].join('\n');
    try {
      await openUrl(`${WHATSAPP_BUG_URL}?text=${encodeURIComponent(text)}`);
    } catch {
      showToast('Impossible d’ouvrir WhatsApp.', 'error');
    }
  }

  async function donate() {
    const amount = Math.round(Number(donateAmount));
    if (!Number.isFinite(amount) || amount < 100) {
      showToast('Le montant minimum est de 100 FCFA.', 'error');
      return;
    }
    try {
      await openUrl(`${WAVE_PAYMENT_URL}?amount=${amount}`);
    } catch {
      showToast('Impossible d’ouvrir Wave.', 'error');
    }
  }
</script>

<section class="surface-card">
  <div class="inline-title">
    <Icon name="bolt" size={16} />
    <h2>Moteur & Réseau</h2>
  </div>

  <div class="grid-2">
    <div>
      <label class="field-label" for="max-conc">Téléchargements simultanés</label>
      <select id="max-conc" bind:value={$settings.maxConcurrent} on:change={save}>
        <option value={1}>1 téléchargement à la fois</option>
        <option value={2}>2 téléchargements simultanés</option>
        <option value={3}>3 téléchargements simultanés</option>
        <option value={4}>4 téléchargements simultanés</option>
        <option value={5}>5 téléchargements simultanés (Max)</option>
      </select>
    </div>

    <div>
      <label class="field-label" for="rate-limit">Plafond de bande passante</label>
      <select id="rate-limit" bind:value={$settings.rateLimit} on:change={save}>
        <option value="">Illimitée (Vitesse maximale)</option>
        <option value="10M">10 Mo/s max</option>
        <option value="5M">5 Mo/s max</option>
        <option value="2M">2 Mo/s max</option>
        <option value="1M">1 Mo/s max</option>
        <option value="500K">500 Ko/s max (Éco)</option>
      </select>
    </div>
  </div>

  <div class="grid-2">
    <div>
      <label class="field-label" for="codec-pref">Codec vidéo préféré</label>
      <select id="codec-pref" bind:value={$settings.codecPref} on:change={save}>
        <option value="modern">Moderne AV1 / VP9 (Haute compression)</option>
        <option value="compat">Classique H.264 (Compatibilité universelle)</option>
      </select>
    </div>

    <div>
      <label class="field-label" for="tpl-input">Modèle de nommage</label>
      <input
        id="tpl-input"
        type="text"
        bind:value={$settings.filenameTemplate}
        on:change={save}
        placeholder="%(title)s (%(quality)s)"
      />
    </div>
  </div>

  <div class="grid-2">
    <div>
      <label class="field-label" for="cookies-file-btn">
        Fichier cookies.txt local (Recommandé pour vidéos privées / anti-bot)
      </label>
      <div class="folder-box">
        <Icon name="settings" size={14} />
        <span class="folder-path" title={$settings.cookiesFilePath || 'Aucun fichier sélectionné'}>
          {$settings.cookiesFilePath
            ? $settings.cookiesFilePath.split(/[\/]/).pop()
            : 'Mode public (sans cookies)'}
        </span>
        {#if $settings.cookiesFilePath}
          <button type="button" class="btn-chip" on:click={clearCookiesFile}>Retirer</button>
        {/if}
        <button id="cookies-file-btn" type="button" class="btn-chip" on:click={selectCookiesFile}>
          Choisir .txt
        </button>
      </div>
    </div>

    <div>
      <label class="field-label" for="cookies-select">
        Ou extraction directe navigateur (Linux / macOS / Firefox)
      </label>
      <select
        id="cookies-select"
        bind:value={$settings.cookiesBrowser}
        disabled={Boolean($settings.cookiesFilePath)}
        on:change={save}
      >
        <option value="none">Désactivé (Mode public — Recommandé Windows)</option>
        <option value="firefox">Mozilla Firefox</option>
        <option value="brave">Brave (nécessite fermeture complète)</option>
        <option value="edge">Microsoft Edge (nécessite fermeture complète)</option>
        <option value="chrome">Google Chrome (nécessite fermeture complète)</option>
        <option value="opera">Opera</option>
        <option value="vivaldi">Vivaldi</option>
      </select>
    </div>
  </div>

  <p class="privacy-note">
    Sécurité : votre fichier cookies.txt reste strictement sur votre appareil et n'est jamais transmis à un serveur tiers.
  </p>

  <div class="section-header" style="padding-top: 4px;">
    <div class="options-bar">
      <label class="check-chip" class:checked={$settings.autoClipboard}>
        <input type="checkbox" bind:checked={$settings.autoClipboard} on:change={save} />
        <span>Presse-papier auto</span>
      </label>
      <label class="check-chip" class:checked={$settings.embedChapters}>
        <input type="checkbox" bind:checked={$settings.embedChapters} on:change={save} />
        <span>Chapitres</span>
      </label>
    </div>

    <button class="btn-secondary" on:click={handleUpdateYtdlp} disabled={isUpdatingEngine}>
      <Icon name="refresh" size={14} />
      <span>{isUpdatingEngine ? 'Mise à jour...' : 'Mettre à jour le moteur'}</span>
    </button>
  </div>

  <div class="engine-box">
    <div class="engine-head">
      <span class="engine-title">
        <Icon name="bolt" size={13} />
        <span>Diagnostic moteur</span>
      </span>
      <div class="engine-actions">
        <button class="btn-chip" on:click={refreshEngineReport} disabled={isRefreshingReport}>
          <Icon name="refresh" size={12} />
          <span>{isRefreshingReport ? 'Lecture...' : 'Actualiser'}</span>
        </button>
        <button class="btn-chip" on:click={copyDiagnostic} disabled={!engineReport}>
          <Icon name="copy" size={12} />
          <span>Copier le diagnostic</span>
        </button>
      </div>
    </div>

    {#if engineReport}
      <div class="engine-grid">
        <span class="engine-key">yt-dlp</span>
        <span class="engine-val">{engineReport.ytdlpVersion}</span>
        <span class="engine-key">FFmpeg</span>
        <span class="engine-val">{engineReport.ffmpegVersion}</span>
        <span class="engine-key">Runtime JS</span>
        <span class="engine-val">{engineReport.jsRuntime}</span>
        <span class="engine-key">Binaire</span>
        <span class="engine-val">{engineReport.engineSource}</span>
      </div>
      {#if engineReport.jsRuntime.startsWith('absent')}
        <p class="engine-warn">
          Compatibilité YouTube réduite : installez Deno (recommandé) ou Node.js.
        </p>
      {/if}
    {:else}
      <p class="engine-warn">Diagnostic indisponible pour le moment.</p>
    {/if}
  </div>

  <div class="divider"></div>

  <div class="inline-title">
    <Icon name="palette" size={16} />
    <h2>Thème Catppuccin</h2>
  </div>

  <div class="theme-grid">
    {#each CATPPUCCIN_THEMES as theme}
      <button
        class="theme-card"
        class:selected={$currentTheme === theme.id}
        on:click={() => applyTheme(theme.id)}
      >
        <div class="theme-top">
          <div class="swatches">
            {#each theme.swatches as color}
              <span style="background-color: {color}"></span>
            {/each}
          </div>
          {#if $currentTheme === theme.id}
            <span class="active-dot"><Icon name="check" size={13} /></span>
          {/if}
        </div>
        <span class="theme-name">{theme.name}</span>
      </button>
    {/each}
  </div>

  <div class="divider"></div>

  <div class="inline-title">
    <Icon name="alert" size={16} />
    <h2>Aide & Soutien</h2>
  </div>

  <div class="support-grid">
    <div class="support-box">
      <span class="support-title">Signaler un bug</span>
      <p class="support-desc">
        Décrivez le problème : votre message s’ouvre dans WhatsApp avec les informations de
        votre système (sans cookies ni données personnelles).
      </p>
      <textarea
        class="support-input"
        rows="3"
        bind:value={bugMessage}
        placeholder="Ex. : le téléchargement s’arrête à 50 % sur cette vidéo…"
      ></textarea>
      <button class="btn-secondary" on:click={reportBug}>
        <Icon name="alert" size={14} />
        <span>Envoyer sur WhatsApp</span>
      </button>
    </div>

    <div class="support-box">
      <span class="support-title">Soutenir Stellify</span>
      <p class="support-desc">
        Stellify reste gratuit. Un don via Wave (minimum 100 FCFA) aide à financer les
        mises à jour.
      </p>
      <div class="donate-row">
        <input
          class="support-input amount"
          type="number"
          min="100"
          step="100"
          bind:value={donateAmount}
          aria-label="Montant du don en FCFA"
        />
        <span class="currency">FCFA</span>
      </div>
      <button class="btn-secondary" on:click={donate}>
        <Icon name="link" size={14} />
        <span>Faire un don avec Wave</span>
      </button>
    </div>
  </div>
</section>

<style>
  .folder-box {
    display: flex;
    align-items: center;
    gap: 8px;
    background: var(--ctp-crust);
    border: 1px solid var(--ctp-surface1);
    padding: 4px 4px 4px 10px;
    border-radius: 10px;
    color: var(--ctp-subtext0);
  }

  .folder-path {
    flex: 1;
    font-size: 0.79rem;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .privacy-note {
    font-size: 0.75rem;
    color: var(--ctp-subtext0);
    background: var(--ctp-crust);
    border: 1px solid var(--ctp-surface0);
    padding: 8px 11px;
    border-radius: 9px;
  }

  .engine-box {
    background: var(--ctp-crust);
    border: 1px solid var(--ctp-surface0);
    border-radius: 12px;
    padding: 10px 12px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .engine-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    flex-wrap: wrap;
  }

  .engine-title {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 0.79rem;
    font-weight: 700;
    color: var(--ctp-subtext1);
  }

  .engine-actions {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }

  .engine-grid {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: 4px 12px;
    font-size: 0.76rem;
  }

  .engine-key {
    color: var(--ctp-subtext0);
    font-weight: 600;
  }

  .engine-val {
    color: var(--ctp-text);
    word-break: break-all;
    font-family: ui-monospace, 'Cascadia Code', monospace;
  }

  .engine-warn {
    font-size: 0.74rem;
    color: var(--ctp-peach);
  }

  .theme-grid {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 10px;
  }

  .theme-card {
    background: var(--ctp-crust);
    border: 1px solid var(--ctp-surface0);
    border-radius: 12px;
    padding: 11px;
    display: flex;
    flex-direction: column;
    gap: 8px;
    cursor: pointer;
    color: var(--ctp-text);
    text-align: left;
  }

  .theme-card.selected {
    border-color: var(--ctp-mauve);
    background: color-mix(in srgb, var(--ctp-mauve) 10%, var(--ctp-crust));
  }

  .theme-top {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }

  .swatches {
    display: flex;
    gap: 5px;
  }

  .swatches span {
    width: 14px;
    height: 14px;
    border-radius: 50%;
  }

  .active-dot {
    color: var(--ctp-mauve);
  }

  .theme-name {
    font-size: 0.8rem;
    font-weight: 700;
  }

  .divider {
    height: 1px;
    background: var(--ctp-surface0);
  }

  .support-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }

  @media (max-width: 640px) {
    .support-grid {
      grid-template-columns: 1fr;
    }
  }

  .support-box {
    background: var(--ctp-crust);
    border: 1px solid var(--ctp-surface0);
    border-radius: 12px;
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .support-title {
    font-size: 0.82rem;
    font-weight: 700;
    color: var(--ctp-text);
  }

  .support-desc {
    font-size: 0.75rem;
    color: var(--ctp-subtext0);
    line-height: 1.45;
  }

  .support-input {
    background: var(--ctp-mantle);
    border: 1px solid var(--ctp-surface1);
    color: var(--ctp-text);
    border-radius: 9px;
    padding: 8px 10px;
    font: inherit;
    font-size: 0.78rem;
    resize: vertical;
  }

  .support-input:focus {
    outline: none;
    border-color: var(--ctp-mauve);
  }

  .donate-row {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .donate-row .amount {
    flex: 1;
  }

  .currency {
    font-size: 0.78rem;
    font-weight: 700;
    color: var(--ctp-subtext0);
  }
</style>
