<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { open } from '@tauri-apps/plugin-dialog';
  import Icon from '../Icon.svelte';
  import { detectPlatform } from '../platforms';
  import { persistSettings, settings, showToast } from '../stores/appState';
  import { PRESETS, QUALITIES, type InspectResult } from '../types';

  export let url = '';
  export let inspectData: InspectResult | null = null;
  export let onDispatchTask: (
    targetUrl: string,
    title: string,
    thumbnail: string,
    playlistSubfolder: string | null,
    clipStart: string,
    clipEnd: string
  ) => void;

  let batchMode = false;
  let batchUrls = '';
  let activePreset = '';
  let showClipTools = false;
  let clipStart = '';
  let clipEnd = '';
  let selectedPlaylistIds: Record<string, boolean> = {};
  let isFetchingMeta = false;
  let isDownloadingThumb = false;

  $: platformBadge = !batchMode ? detectPlatform(url) : null;
  $: batchParsedUrls = batchUrls
    .split(/\r?\n/)
    .map((l) => l.trim())
    .filter((l) => l.startsWith('http://') || l.startsWith('https://'));
  $: selectedPlaylistCount = inspectData?.isPlaylist
    ? inspectData.entries.filter((e) => selectedPlaylistIds[e.id]).length
    : 0;

  function applyPreset(presetId: string) {
    activePreset = presetId;
    settings.update((s) => {
      const next = { ...s };
      if (presetId === 'music') {
        next.quality = 'audio';
        next.audioFormat = 'mp3';
        next.audioBitrate = '320K';
        next.sponsorblock = true;
        showToast('Préréglage Musique / Podcast activé (MP3 320k + SponsorBlock)', 'success');
      } else if (presetId === 'mobile') {
        next.quality = '720';
        next.container = 'mp4';
        next.codecPref = 'compat';
        next.embedSubtitles = false;
        showToast('Préréglage Mobile / WhatsApp activé (MP4 720p H.264)', 'success');
      } else if (presetId === 'archive') {
        next.quality = '1080';
        next.container = 'mkv';
        next.codecPref = 'modern';
        next.embedSubtitles = true;
        next.embedChapters = true;
        showToast('Préréglage Montage / Archive activé (MKV 1080p AV1/VP9)', 'success');
      } else if (presetId === 'eco') {
        next.quality = '480';
        next.container = 'mp4';
        next.codecPref = 'modern';
        next.rateLimit = '1M';
        showToast('Préréglage Éco Data activé (480p • 1 Mo/s max)', 'success');
      }
      persistSettings(next);
      return next;
    });
  }

  async function selectFolder() {
    const selected = await open({
      directory: true,
      multiple: false,
      defaultPath: $settings.outputDir
    });
    if (typeof selected === 'string') {
      persistSettings({ ...$settings, outputDir: selected });
    }
  }

  function handleImportTxtFile(e: Event) {
    const input = e.target as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;
    const reader = new FileReader();
    reader.onload = () => {
      const content = String(reader.result || '');
      batchUrls = batchUrls ? `${batchUrls}\n${content}` : content;
      showToast('Liens importés depuis le fichier texte !', 'success');
    };
    reader.readAsText(file);
    input.value = '';
  }

  async function handleInspect() {
    if (!url.trim()) {
      showToast('Veuillez coller un lien vidéo ou playlist avant de lancer un aperçu.', 'error');
      return;
    }
    isFetchingMeta = true;
    inspectData = null;
    selectedPlaylistIds = {};
    try {
      const res = await invoke<InspectResult>('inspect_url', {
        url: url.trim(),
        cookiesBrowser: $settings.cookiesBrowser,
        cookiesFilePath: $settings.cookiesFilePath || ''
      });
      inspectData = res;
      if (res.isPlaylist) {
        const map: Record<string, boolean> = {};
        for (const entry of res.entries) {
          map[entry.id] = true;
        }
        selectedPlaylistIds = map;
      }
    } catch (err) {
      showToast(String(err), 'error');
    } finally {
      isFetchingMeta = false;
    }
  }

  function toggleAllPlaylist(selectAll: boolean) {
    if (!inspectData?.isPlaylist) return;
    const map: Record<string, boolean> = {};
    for (const entry of inspectData.entries) {
      map[entry.id] = selectAll;
    }
    selectedPlaylistIds = map;
  }

  async function handleDownloadThumbnail() {
    if (!url.trim()) {
      showToast("Collez d'abord le lien de la vidéo.", 'error');
      return;
    }
    isDownloadingThumb = true;
    try {
      const msg = await invoke<string>('download_thumbnail_only', {
        url: url.trim(),
        outputDir: $settings.outputDir,
        cookiesBrowser: $settings.cookiesBrowser,
        cookiesFilePath: $settings.cookiesFilePath || ''
      });
      showToast(msg, 'success');
    } catch (err) {
      showToast(String(err), 'error');
    } finally {
      isDownloadingThumb = false;
    }
  }

  async function handleAddDownload() {
    if (batchMode) {
      if (batchParsedUrls.length === 0) {
        showToast('Collez au moins un lien valide (commençant par http:// ou https://).', 'error');
        return;
      }
      for (const link of batchParsedUrls) {
        onDispatchTask(link, link, '', null, clipStart, clipEnd);
      }
      showToast(`${batchParsedUrls.length} lien(s) ajouté(s) à la file !`, 'success');
      batchUrls = '';
      return;
    }

    const targetUrl = url.trim();
    if (!targetUrl) {
      showToast('Veuillez coller un lien vidéo ou playlist valide.', 'error');
      return;
    }

    if (inspectData?.isPlaylist) {
      const chosen = inspectData.entries.filter((e) => selectedPlaylistIds[e.id]);
      if (chosen.length === 0) {
        showToast('Sélectionnez au moins une vidéo dans la playlist.', 'error');
        return;
      }
      const folderName = inspectData.title;
      for (const item of chosen) {
        onDispatchTask(item.url, item.title, item.thumbnail, folderName, clipStart, clipEnd);
      }
      showToast(
        `${chosen.length} vidéo(s) ajoutée(s) dans le sous-dossier "${folderName}" !`,
        'success'
      );
      url = '';
      inspectData = null;
      return;
    }

    if (!inspectData && targetUrl.includes('list=')) {
      await handleInspect();
      if ((inspectData as InspectResult | null)?.isPlaylist) {
        showToast('Playlist détectée ! Choisissez vos vidéos puis cliquez sur Ajouter.', 'success');
        return;
      }
    }

    onDispatchTask(
      targetUrl,
      inspectData?.title || targetUrl,
      inspectData?.thumbnail || '',
      null,
      clipStart,
      clipEnd
    );
    url = '';
    inspectData = null;
  }
</script>

<section class="surface-card">
  <div class="presets-strip">
    {#each PRESETS as p}
      <button
        type="button"
        class="preset-card"
        class:active={activePreset === p.id}
        on:click={() => applyPreset(p.id)}
      >
        <span class="preset-icon"><Icon name={p.icon} size={15} /></span>
        <span class="preset-info">
          <strong>{p.label}</strong>
          <small>{p.desc}</small>
        </span>
      </button>
    {/each}
  </div>

  <div class="field-group">
    <div class="label-row">
      <label class="field-label" for="url-input">
        <Icon name="link" size={13} />
        <span>
          {batchMode
            ? `Import par lot (${batchParsedUrls.length} lien(s) prêt(s))`
            : 'Lien vidéo, musique ou playlist'}
        </span>
      </label>

      <div class="label-actions">
        {#if platformBadge}
          <span
            class="platform-pill"
            style="border-color: {platformBadge.color}; color: {platformBadge.color}"
          >
            {platformBadge.name}
          </span>
        {/if}
        <button
          type="button"
          class="btn-chip"
          class:active={batchMode}
          on:click={() => {
            batchMode = !batchMode;
            inspectData = null;
          }}
        >
          <Icon name="layers" size={13} />
          <span>{batchMode ? 'Lien unique' : 'Mode multi-liens'}</span>
        </button>
      </div>
    </div>

    {#if batchMode}
      <div class="batch-box">
        <textarea
          rows="4"
          bind:value={batchUrls}
          placeholder="Collez plusieurs URL ici (un lien par ligne)..."
        ></textarea>
        <div class="batch-footer">
          <label class="btn-secondary" style="cursor: pointer;">
            <Icon name="copy" size={14} />
            <span>Importer un fichier .txt</span>
            <input type="file" accept=".txt" hidden on:change={handleImportTxtFile} />
          </label>
          {#if batchUrls}
            <button class="btn-ghost" on:click={() => (batchUrls = '')}>
              <Icon name="trash" size={13} />
              <span>Vider</span>
            </button>
          {/if}
        </div>
      </div>
    {:else}
      <div class="url-row">
        <div class="input-with-icon">
          <span class="input-prefix"><Icon name="search" size={15} /></span>
          <input
            id="url-input"
            type="text"
            bind:value={url}
            placeholder="YouTube, Playlist, TikTok, X/Twitter, Instagram, SoundCloud..."
            on:keydown={(e) => e.key === 'Enter' && handleAddDownload()}
          />
        </div>
        <button class="btn-secondary" on:click={handleInspect} disabled={isFetchingMeta}>
          <Icon name="eye" size={14} />
          <span>{isFetchingMeta ? 'Analyse...' : 'Aperçu'}</span>
        </button>
        <button
          class="btn-secondary"
          title="Télécharger uniquement la miniature HD"
          on:click={handleDownloadThumbnail}
          disabled={isDownloadingThumb}
        >
          <Icon name="image" size={14} />
          <span>{isDownloadingThumb ? '...' : 'Miniature'}</span>
        </button>
      </div>
    {/if}
  </div>

  {#if inspectData && !batchMode}
    {#if inspectData.isPlaylist}
      <div class="playlist-box">
        <div class="playlist-header">
          <div>
            <h3>{inspectData.title}</h3>
            <p>
              {inspectData.uploader} • {selectedPlaylistCount}/{inspectData.entries.length} vidéo(s) • Sous-dossier dédié
            </p>
          </div>
          <div class="playlist-controls">
            <button class="btn-chip" on:click={() => toggleAllPlaylist(true)}>Tout</button>
            <button class="btn-chip" on:click={() => toggleAllPlaylist(false)}>Aucun</button>
          </div>
        </div>

        <div class="playlist-entries">
          {#each inspectData.entries as entry, i}
            <label class="playlist-entry">
              <input type="checkbox" bind:checked={selectedPlaylistIds[entry.id]} />
              <span class="entry-idx">{i + 1}.</span>
              <span class="entry-title" title={entry.title}>{entry.title}</span>
              <span class="entry-dur">{entry.duration}</span>
            </label>
          {/each}
        </div>
      </div>
    {:else}
      <div class="meta-preview">
        {#if inspectData.thumbnail}
          <img src={inspectData.thumbnail} alt={inspectData.title} />
        {/if}
        <div class="meta-info">
          <h3>{inspectData.title}</h3>
          <p>{inspectData.uploader} • {inspectData.duration}</p>
        </div>
      </div>
    {/if}
  {/if}

  <div class="grid-3">
    <div>
      <label class="field-label" for="quality-select">Qualité</label>
      <select id="quality-select" bind:value={$settings.quality}>
        {#each QUALITIES as q}
          <option value={q.value}>{q.label}</option>
        {/each}
      </select>
    </div>

    {#if $settings.quality === 'audio'}
      <div>
        <label class="field-label" for="audio-fmt">Format & Débit Audio</label>
        <div class="split-select">
          <select id="audio-fmt" bind:value={$settings.audioFormat}>
            <option value="mp3">MP3</option>
            <option value="m4a">M4A</option>
            <option value="flac">FLAC</option>
            <option value="wav">WAV</option>
            <option value="opus">OPUS</option>
          </select>
          <select bind:value={$settings.audioBitrate} aria-label="Débit audio">
            <option value="128K">128k</option>
            <option value="192K">192k</option>
            <option value="320K">320k</option>
          </select>
        </div>
      </div>
    {:else}
      <div>
        <label class="field-label" for="container-select">Conteneur vidéo</label>
        <select id="container-select" bind:value={$settings.container}>
          <option value="mp4">MP4 (Universel)</option>
          <option value="mkv">MKV (Sans perte)</option>
          <option value="webm">WebM (Natif)</option>
        </select>
      </div>
    {/if}

    <div>
      <label class="field-label" for="folder-btn">Destination</label>
      <div class="folder-box">
        <Icon name="folder" size={14} />
        <span class="folder-path" title={$settings.outputDir}>{$settings.outputDir}</span>
        <button id="folder-btn" class="btn-chip" on:click={selectFolder}>Parcourir</button>
      </div>
    </div>
  </div>

  <div class="options-bar">
    {#if $settings.quality !== 'audio'}
      <label class="check-chip" class:checked={$settings.embedSubtitles}>
        <input type="checkbox" bind:checked={$settings.embedSubtitles} />
        <span>Sous-titres</span>
        {#if $settings.embedSubtitles}
          <select class="mini-select" bind:value={$settings.subtitleLang}>
            <option value="fr">FR</option>
            <option value="en">EN</option>
          </select>
        {/if}
      </label>
    {/if}

    <label class="check-chip" class:checked={$settings.sponsorblock}>
      <input type="checkbox" bind:checked={$settings.sponsorblock} />
      <span>SponsorBlock</span>
    </label>

    <label class="check-chip" class:checked={$settings.splitChapters}>
      <input type="checkbox" bind:checked={$settings.splitChapters} />
      <span>Découper chapitres</span>
    </label>

    <button
      type="button"
      class="check-chip"
      class:checked={showClipTools}
      on:click={() => (showClipTools = !showClipTools)}
    >
      <Icon name="scissors" size={13} />
      <span>Extrait précis</span>
    </button>
  </div>

  {#if showClipTools}
    <div class="clip-box">
      <div>
        <label class="field-label" for="clip-start">Début (ex: 00:45)</label>
        <input id="clip-start" type="text" bind:value={clipStart} placeholder="00:00" />
      </div>
      <div>
        <label class="field-label" for="clip-end">Fin (ex: 02:30)</label>
        <input id="clip-end" type="text" bind:value={clipEnd} placeholder="Fin de vidéo" />
      </div>
    </div>
  {/if}

  <button class="btn-primary" on:click={handleAddDownload}>
    <Icon name="download" size={17} />
    <span>
      {#if batchMode}
        Lancer les {batchParsedUrls.length} téléchargement(s)
      {:else if inspectData?.isPlaylist}
        Télécharger les {selectedPlaylistCount} vidéo(s) sélectionnée(s)
      {:else}
        Démarrer le téléchargement
      {/if}
    </span>
  </button>
</section>

<style>
  .presets-strip {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 8px;
  }

  .preset-card {
    display: flex;
    align-items: center;
    gap: 9px;
    background: var(--ctp-crust);
    border: 1px solid var(--ctp-surface0);
    border-radius: 11px;
    padding: 9px 10px;
    text-align: left;
    cursor: pointer;
    color: var(--ctp-text);
    transition: all 0.15s ease;
  }

  .preset-card:hover {
    border-color: var(--ctp-surface1);
    transform: translateY(-1px);
  }

  .preset-card.active {
    border-color: var(--ctp-mauve);
    background: color-mix(in srgb, var(--ctp-mauve) 10%, var(--ctp-crust));
  }

  .preset-icon {
    width: 28px;
    height: 28px;
    border-radius: 8px;
    background: var(--ctp-mantle);
    color: var(--ctp-mauve);
    display: grid;
    place-items: center;
    flex-shrink: 0;
  }

  .preset-info {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .preset-info strong {
    font-size: 0.76rem;
    font-weight: 700;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .preset-info small {
    font-size: 0.68rem;
    color: var(--ctp-subtext0);
  }

  .field-group {
    display: flex;
    flex-direction: column;
    gap: 7px;
  }

  .label-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }

  .label-row .field-label {
    margin-bottom: 0;
  }

  .label-actions {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .platform-pill {
    font-size: 0.7rem;
    font-weight: 800;
    padding: 2px 9px;
    border-radius: 999px;
    border: 1px solid;
    background: var(--ctp-crust);
  }

  .url-row {
    display: flex;
    gap: 8px;
  }

  .batch-box {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .batch-footer {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }

  .split-select {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 6px;
  }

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

  .mini-select {
    width: auto;
    padding: 2px 6px;
    font-size: 0.74rem;
    border-radius: 6px;
  }

  .clip-box {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
    background: var(--ctp-crust);
    padding: 12px;
    border-radius: 11px;
    border: 1px solid var(--ctp-surface0);
  }

  .meta-preview {
    display: flex;
    gap: 12px;
    background: var(--ctp-crust);
    padding: 10px;
    border-radius: 12px;
    border: 1px solid var(--ctp-surface0);
    align-items: center;
  }

  .meta-preview img {
    width: 104px;
    height: 58px;
    object-fit: cover;
    border-radius: 8px;
  }

  .meta-info h3 {
    font-size: 0.88rem;
    margin-bottom: 4px;
  }

  .meta-info p {
    font-size: 0.76rem;
    color: var(--ctp-subtext0);
  }

  .playlist-box {
    background: var(--ctp-crust);
    border: 1px solid var(--ctp-surface1);
    border-radius: 12px;
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .playlist-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 10px;
  }

  .playlist-header h3 {
    font-size: 0.88rem;
    color: var(--ctp-mauve);
  }

  .playlist-header p {
    font-size: 0.75rem;
    color: var(--ctp-subtext0);
  }

  .playlist-controls {
    display: flex;
    gap: 6px;
  }

  .playlist-entries {
    max-height: 180px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 5px;
    padding-right: 4px;
  }

  .playlist-entry {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 5px 8px;
    border-radius: 7px;
    background: var(--ctp-mantle);
    font-size: 0.79rem;
    cursor: pointer;
  }

  .entry-idx {
    color: var(--ctp-subtext0);
    font-weight: 700;
  }

  .entry-title {
    flex: 1;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .entry-dur {
    font-size: 0.73rem;
    color: var(--ctp-blue);
    font-weight: 600;
  }
</style>
