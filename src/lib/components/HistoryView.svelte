<script lang="ts">
  import { convertFileSrc, invoke } from '@tauri-apps/api/core';
  import Icon from '../Icon.svelte';
  import { history, persistHistory, previewMedia, showToast } from '../stores/appState';
  import type { HistoryItem } from '../types';

  export let onRedownload: (item: HistoryItem) => void;

  let historySearch = '';

  $: filteredHistory = $history.filter(
    (h) =>
      h.title.toLowerCase().includes(historySearch.toLowerCase()) ||
      h.platform.toLowerCase().includes(historySearch.toLowerCase())
  );

  function openMediaPreview(title: string, filePath?: string) {
    if (!filePath) {
      showToast('Chemin du fichier introuvable pour la prévisualisation.', 'error');
      return;
    }
    const lower = filePath.toLowerCase();
    const isAudio = ['.mp3', '.m4a', '.flac', '.wav', '.opus', '.ogg'].some((ext) =>
      lower.endsWith(ext)
    );
    previewMedia.set({
      title,
      src: convertFileSrc(filePath),
      isAudio
    });
  }

  async function copyFilePath(filePath?: string) {
    if (!filePath) return;
    try {
      await navigator.clipboard.writeText(filePath);
      showToast('Chemin du fichier copié dans le presse-papier !', 'success');
    } catch {}
  }

  async function handleOpenFolder(dir: string) {
    try {
      await invoke('open_folder_in_explorer', { folderPath: dir });
    } catch (err) {
      showToast(String(err), 'error');
    }
  }
</script>

<section class="surface-card">
  <div class="section-header">
    <div class="inline-title">
      <Icon name="history" size={16} />
      <h2>Historique local ({$history.length})</h2>
    </div>
    {#if $history.length > 0}
      <button class="btn-ghost" on:click={() => persistHistory([])}>
        <Icon name="trash" size={13} />
        <span>Tout effacer</span>
      </button>
    {/if}
  </div>

  <div class="input-with-icon">
    <span class="input-prefix"><Icon name="search" size={15} /></span>
    <input
      type="text"
      bind:value={historySearch}
      placeholder="Filtrer par titre ou plateforme (YouTube, TikTok, SoundCloud...)..."
    />
  </div>

  {#if filteredHistory.length === 0}
    <div class="empty-inline">
      <Icon name="history" size={22} />
      <p>Aucun élément trouvé dans votre historique.</p>
    </div>
  {:else}
    <div class="task-list">
      {#each filteredHistory as item (item.id)}
        <div class="task-item">
          {#if item.thumbnail}
            <img src={item.thumbnail} alt="" class="task-thumb" />
          {:else}
            <div class="task-thumb-placeholder">
              <Icon name="film" size={18} />
            </div>
          {/if}
          <div class="task-body">
            <div class="task-top">
              <span class="task-title" title={item.title}>{item.title}</span>
              <span class="badge">{item.qualityLabel}</span>
            </div>
            <div class="task-bottom">
              <span>{item.platform} • {item.completedAt}</span>
              <div class="task-actions">
                {#if item.filePath}
                  <button
                    class="btn-icon"
                    on:click={() => openMediaPreview(item.title, item.filePath)}
                  >
                    <Icon name="play" size={13} />
                    <span>Lire</span>
                  </button>
                  <button
                    class="btn-icon"
                    title="Copier le chemin du fichier"
                    on:click={() => copyFilePath(item.filePath)}
                  >
                    <Icon name="copy" size={13} />
                  </button>
                {/if}
                <button class="btn-icon" on:click={() => handleOpenFolder(item.targetDir)}>
                  <Icon name="folder" size={13} />
                  <span>Dossier</span>
                </button>
                <button class="btn-icon" on:click={() => onRedownload(item)}>
                  <Icon name="refresh" size={13} />
                  <span>Relancer</span>
                </button>
              </div>
            </div>
          </div>
        </div>
      {/each}
    </div>
  {/if}
</section>

<style>
  .empty-inline {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    padding: 26px 0;
    color: var(--ctp-subtext0);
    font-size: 0.84rem;
  }
</style>
