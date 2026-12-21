<script lang="ts">
  import { convertFileSrc, invoke } from '@tauri-apps/api/core';
  import Icon from '../Icon.svelte';
  import { previewMedia, showToast, tasks } from '../stores/appState';
  import type { DownloadTask } from '../types';

  export let sleepAfterQueue = false;
  export let onRetryTask: (task: DownloadTask, forceAutoQuality?: boolean) => void;
  export let onOpenSettings: () => void;

  function formatBytes(bytes?: number): string {
    if (bytes === undefined || !Number.isFinite(bytes) || bytes < 0) return '';
    if (bytes < 1024) return `${bytes} o`;
    const units = ['Ko', 'Mo', 'Go', 'To'];
    let value = bytes / 1024;
    let unit = 0;
    while (value >= 1024 && unit < units.length - 1) {
      value /= 1024;
      unit++;
    }
    return `${value.toLocaleString('fr-FR', { maximumFractionDigits: value >= 100 ? 0 : 1 })} ${units[unit]}`;
  }

  function parseErrorAction(raw?: string): {
    text: string;
    action: 'settings' | 'auto_quality' | 'retry' | null;
  } {
    if (!raw) return { text: 'Erreur inconnue', action: null };
    if (raw.startsWith('[ACTION:SETTINGS]')) {
      return {
        text: raw.replace('[ACTION:SETTINGS]', '').trim(),
        action: 'settings'
      };
    }
    if (raw.startsWith('[ACTION:AUTO_QUALITY]')) {
      return {
        text: raw.replace('[ACTION:AUTO_QUALITY]', '').trim(),
        action: 'auto_quality'
      };
    }
    if (raw.startsWith('[ACTION:RETRY]')) {
      return {
        text: raw.replace('[ACTION:RETRY]', '').trim(),
        action: 'retry'
      };
    }
    return { text: raw, action: null };
  }

  async function copyErrorDetail(raw?: string) {
    const clean = parseErrorAction(raw).text;
    try {
      await navigator.clipboard.writeText(clean);
      showToast("Message d'erreur copié dans le presse-papier.", 'success');
    } catch {
      showToast('Impossible de copier le message.', 'error');
    }
  }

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

  async function handleTogglePause(id: string) {
    try {
      await invoke('toggle_pause_task', { id });
    } catch (err) {
      showToast(String(err), 'error');
    }
  }

  async function handleCancel(task: DownloadTask) {
    try {
      await invoke('cancel_task', { id: task.id, outputDir: task.targetDir });
    } catch (err) {
      showToast(String(err), 'error');
    }
  }

  function handleDismiss(id: string) {
    tasks.update((list) => list.filter((t) => t.id !== id));
  }

  async function handleOpenFolder(dir: string) {
    try {
      await invoke('open_folder_in_explorer', { folderPath: dir });
    } catch (err) {
      showToast(String(err), 'error');
    }
  }

  function clearFinished() {
    tasks.update((list) =>
      list.filter((t) => !['completed', 'cancelled', 'error'].includes(t.status))
    );
  }
</script>

{#if $tasks.length > 0}
  <section class="surface-card">
    <div class="section-header">
      <div class="inline-title">
        <Icon name="layers" size={16} />
        <h2>File active ({$tasks.length})</h2>
      </div>
      <div class="header-actions">
        <label class="check-chip compact" class:checked={sleepAfterQueue}>
          <input type="checkbox" bind:checked={sleepAfterQueue} />
          <Icon name="moon" size={13} />
          <span>Veille auto en fin de file</span>
        </label>
        <button class="btn-ghost" on:click={clearFinished}>
          <Icon name="trash" size={13} />
          <span>Nettoyer</span>
        </button>
      </div>
    </div>

    <div class="task-list">
      {#each $tasks as task (task.id)}
        {@const parsedErr = task.status === 'error' ? parseErrorAction(task.errorMessage) : null}
        {@const indeterminate =
          Boolean(task.indeterminate) || ['merging', 'postprocessing'].includes(task.status)}
        {@const downloadedLabel = formatBytes(task.downloadedBytes)}
        <div class="task-item {task.status}">
          {#if task.thumbnail}
            <img src={task.thumbnail} alt="" class="task-thumb" />
          {:else}
            <div class="task-thumb-placeholder">
              <Icon name="film" size={18} />
            </div>
          {/if}
          <div class="task-body">
            <div class="task-top">
              <span class="task-title" title={task.title}>{task.title}</span>
              <span class="badge">{task.qualityLabel}</span>
              {#if task.subtitlesStatus === 'verified'}
                <span class="sub-badge ok" title="Sous-titres vérifiés sur le disque">
                  <Icon name="check" size={10} />
                  <span>Sous-titres</span>
                </span>
              {:else if task.subtitlesStatus === 'missing'}
                <span class="sub-badge missing" title="Sous-titres demandés mais introuvables">
                  <span>Sous-titres indisponibles</span>
                </span>
              {/if}
            </div>

            <div class="progress-track" class:indeterminate aria-hidden="true">
              {#if indeterminate}
                <div class="progress-pulse"></div>
              {:else}
                <div
                  class="progress-fill {task.status}"
                  style="width: {Math.max(0, Math.min(100, task.percent))}%"
                ></div>
              {/if}
            </div>

            <div class="task-bottom" class:error-layout={task.status === 'error'}>
              <span
                class="status-text"
                class:error-text={task.status === 'error'}
                title={parsedErr ? parsedErr.text : ''}
              >
                {#if task.status === 'completed'}
                  Terminé • Prêt sur le disque
                {:else if task.status === 'cancelled'}
                  Annulé
                {:else if parsedErr}
                  {parsedErr.text}
                {:else if task.status === 'processing'}
                  Post-traitement FFmpeg en cours...
                {:else if task.status === 'merging'}
                  Fusion des pistes (FFmpeg)...
                {:else if task.status === 'postprocessing'}
                  Post-traitement (sous-titres, métadonnées)...
                {:else if task.status === 'paused'}
                  En pause • {task.percent.toFixed(1)}%
                {:else if indeterminate}
                  <span class="mini-spinner" aria-hidden="true"></span>
                  {#if downloadedLabel}{downloadedLabel} téléchargés{:else}Téléchargement en cours…{/if}
                  {#if task.speed && task.speed !== '-'} • {task.speed}{/if}
                {:else}
                  {task.percent.toFixed(1)}% • {task.speed} • {task.eta}
                {/if}
              </span>

              <div class="task-actions">
                {#if task.status === 'completed'}
                  {#if task.filePath}
                    <button
                      class="btn-icon"
                      on:click={() => openMediaPreview(task.title, task.filePath)}
                    >
                      <Icon name="play" size={13} />
                      <span>Lire</span>
                    </button>
                  {/if}
                  <button class="btn-icon" on:click={() => handleOpenFolder(task.targetDir)}>
                    <Icon name="folder" size={13} />
                    <span>Dossier</span>
                  </button>
                {/if}

                {#if ['downloading', 'paused', 'queued'].includes(task.status)}
                  <button
                    class="btn-icon"
                    disabled={task.status === 'queued'}
                    title={task.status === 'queued'
                      ? "En file d'attente..."
                      : task.status === 'paused'
                        ? 'Reprendre le téléchargement'
                        : 'Mettre en pause'}
                    on:click={() => handleTogglePause(task.id)}
                  >
                    <Icon name={task.status === 'paused' ? 'play' : 'pause'} size={13} />
                    <span>{task.status === 'paused' ? 'Reprendre' : 'Pause'}</span>
                  </button>
                  <button class="btn-icon danger" on:click={() => handleCancel(task)}>
                    <Icon name="close" size={13} />
                    <span>Annuler</span>
                  </button>
                {/if}

                {#if ['error', 'cancelled'].includes(task.status)}
                  {#if parsedErr?.action === 'settings'}
                    <button class="btn-icon fix" on:click={onOpenSettings}>
                      <Icon name="settings" size={13} />
                      <span>Cookies / Paramètres</span>
                    </button>
                  {:else if parsedErr?.action === 'auto_quality'}
                    <button class="btn-icon fix" on:click={() => onRetryTask(task, true)}>
                      <Icon name="sparkle" size={13} />
                      <span>Qualité Auto</span>
                    </button>
                  {:else if parsedErr?.action === 'retry'}
                    <button class="btn-icon fix" on:click={() => onRetryTask(task, false)}>
                      <Icon name="refresh" size={13} />
                      <span>Réessayer (autre client)</span>
                    </button>
                  {/if}

                  {#if parsedErr?.action !== 'retry'}
                    <button class="btn-icon retry" on:click={() => onRetryTask(task, false)}>
                      <Icon name="refresh" size={13} />
                      <span>Réessayer</span>
                    </button>
                  {/if}

                  {#if task.status === 'error'}
                    <button
                      class="btn-icon"
                      title="Copier le détail de l'erreur"
                      on:click={() => copyErrorDetail(task.errorMessage)}
                    >
                      <Icon name="copy" size={13} />
                    </button>
                  {/if}

                  <button
                    class="btn-icon danger"
                    title="Retirer de la file"
                    on:click={() => handleDismiss(task.id)}
                  >
                    <Icon name="close" size={13} />
                  </button>
                {/if}
              </div>
            </div>
          </div>
        </div>
      {/each}
    </div>
  </section>
{:else}
  <section class="empty-card">
    <div class="empty-icon">
      <Icon name="sparkle" size={24} />
    </div>
    <h3>Aucun téléchargement en cours</h3>
    <p>Collez un lien vidéo, audio ou une playlist ci-dessus pour lancer Stellify.</p>
  </section>
{/if}

<style>
  .empty-card {
    background: var(--ctp-mantle);
    border: 1px dashed var(--ctp-surface1);
    border-radius: 16px;
    padding: 32px 20px;
    text-align: center;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
  }

  .empty-icon {
    width: 44px;
    height: 44px;
    border-radius: 12px;
    background: var(--ctp-crust);
    color: var(--ctp-mauve);
    display: grid;
    place-items: center;
    margin-bottom: 4px;
  }

  .empty-card h3 {
    font-size: 0.92rem;
    font-weight: 700;
  }

  .empty-card p {
    font-size: 0.8rem;
    color: var(--ctp-subtext0);
  }

  .task-bottom.error-layout {
    flex-direction: column;
    align-items: flex-start;
    gap: 8px;
  }

  .status-text {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    padding-right: 8px;
  }

  .status-text.error-text {
    white-space: normal;
    line-height: 1.38;
    color: var(--ctp-red);
    font-weight: 500;
  }

  .task-actions {
    flex-shrink: 0;
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  .btn-icon:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .btn-icon.fix {
    background: color-mix(in srgb, var(--ctp-mauve) 24%, var(--ctp-surface0));
    color: var(--ctp-mauve);
  }

  .btn-icon.fix:hover {
    background: var(--ctp-mauve);
    color: var(--ctp-crust);
  }

  .btn-icon.retry {
    background: color-mix(in srgb, var(--ctp-blue) 22%, var(--ctp-surface0));
    color: var(--ctp-blue);
  }

  .btn-icon.retry:hover {
    background: var(--ctp-blue);
    color: var(--ctp-crust);
  }

  .progress-track {
    height: 6px;
    background: var(--ctp-surface0);
    border-radius: 999px;
    overflow: hidden;
  }

  .progress-fill {
    height: 100%;
    background: linear-gradient(90deg, var(--ctp-blue), var(--ctp-mauve));
    transition: width 0.2s ease;
  }

  .progress-fill.completed {
    background: var(--ctp-green);
  }

  .progress-fill.paused {
    background: var(--ctp-peach);
  }

  .progress-fill.error {
    background: var(--ctp-red);
  }

  .progress-track.indeterminate {
    position: relative;
  }

  .progress-pulse {
    position: absolute;
    top: 0;
    bottom: 0;
    left: 0;
    width: 35%;
    background: linear-gradient(90deg, transparent, var(--ctp-blue), var(--ctp-mauve), transparent);
    animation: progress-slide 1.15s ease-in-out infinite;
  }

  @keyframes progress-slide {
    0% {
      transform: translateX(-110%);
    }
    100% {
      transform: translateX(310%);
    }
  }

  .mini-spinner {
    display: inline-block;
    width: 11px;
    height: 11px;
    margin-right: 5px;
    vertical-align: -1px;
    border: 2px solid var(--ctp-surface1);
    border-top-color: var(--ctp-blue);
    border-radius: 50%;
    animation: mini-spin 0.8s linear infinite;
  }

  @keyframes mini-spin {
    to {
      transform: rotate(360deg);
    }
  }

  .sub-badge {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    flex-shrink: 0;
    padding: 2px 6px;
    border-radius: 999px;
    font-size: 0.66rem;
    font-weight: 600;
    line-height: 1.3;
  }

  .sub-badge.ok {
    color: var(--ctp-green);
    background: color-mix(in srgb, var(--ctp-green) 14%, transparent);
  }

  .sub-badge.missing {
    color: var(--ctp-peach);
    background: color-mix(in srgb, var(--ctp-peach) 14%, transparent);
  }

  @media (prefers-reduced-motion: reduce) {
    .mini-spinner,
    .progress-pulse {
      animation: none;
    }

    .progress-pulse {
      width: 100%;
      opacity: 0.55;
    }
  }
</style>
