<script lang="ts">
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { listen } from '@tauri-apps/api/event';
  import { downloadDir } from '@tauri-apps/api/path';
  import { get } from 'svelte/store';
  import DownloadForm from './lib/components/DownloadForm.svelte';
  import HeaderNav from './lib/components/HeaderNav.svelte';
  import HistoryView from './lib/components/HistoryView.svelte';
  import MediaModal from './lib/components/MediaModal.svelte';
  import QueueList from './lib/components/QueueList.svelte';
  import SettingsView from './lib/components/SettingsView.svelte';
  import Titlebar from './lib/components/Titlebar.svelte';
  import Icon from './lib/Icon.svelte';
  import { detectPlatform } from './lib/platforms';
  import {
    history,
    loadInitialState,
    persistHistory,
    settings,
    showToast,
    tasks,
    toast
  } from './lib/stores/appState';
  import {
    QUALITIES,
    type DownloadTask,
    type HistoryItem,
    type InspectResult,
    type SavedTaskParams,
    type TaskUpdatePayload
  } from './lib/types';
  import './themes.css';
  import './styles/app.css';

  let activeTab: 'downloader' | 'history' | 'settings' = 'downloader';
  let url = '';
  let inspectData: InspectResult | null = null;
  let lastClipboardUrl = '';
  let sleepAfterQueue = false;

  $: activeTasksCount = $tasks.filter((t) =>
    ['queued', 'downloading', 'paused', 'processing', 'merging', 'postprocessing'].includes(
      t.status
    )
  ).length;

  function notifySystem(title: string, body: string) {
    if (!('Notification' in window)) return;
    if (Notification.permission === 'granted') {
      new Notification(title, { body });
    } else if (Notification.permission !== 'denied') {
      Notification.requestPermission().then((perm) => {
        if (perm === 'granted') new Notification(title, { body });
      });
    }
  }

  async function checkClipboardOnFocus() {
    const s = get(settings);
    if (!s.autoClipboard || !navigator.clipboard?.readText) return;
    try {
      const text = (await navigator.clipboard.readText()).trim();
      if (
        text &&
        text !== lastClipboardUrl &&
        text !== url.trim() &&
        detectPlatform(text) !== null
      ) {
        lastClipboardUrl = text;
        url = text;
        inspectData = null;
        showToast('Lien détecté dans le presse-papier et collé automatiquement !', 'success');
      }
    } catch {}
  }

  onMount(() => {
    let unlisten: (() => void) | undefined;

    (async () => {
      const defDir = await downloadDir();
      const loaded = loadInitialState(defDir);
      await invoke('set_max_concurrent', { max: loaded.maxConcurrent });

      window.addEventListener('focus', checkClipboardOnFocus);

      unlisten = await listen<TaskUpdatePayload>('task-update', (event) => {
      const upd = event.payload;
      let justCompletedTask: DownloadTask | null = null;

      tasks.update((list) =>
        list.map((t) => {
          if (t.id !== upd.id) return t;
          const nextTask: DownloadTask = {
            ...t,
            status: upd.status,
            percent: upd.percent >= 0 ? upd.percent : t.percent,
            speed: upd.speed,
            eta: upd.eta,
            errorMessage: upd.errorMessage,
            filePath: upd.filePath || t.filePath,
            indeterminate: upd.indeterminate ?? false,
            downloadedBytes: upd.downloadedBytes ?? t.downloadedBytes,
            subtitlesStatus: upd.subtitlesStatus ?? t.subtitlesStatus
          };
          if (upd.status === 'completed' && t.status !== 'completed') {
            justCompletedTask = nextTask;
          }
          return nextTask;
        })
      );

      if (justCompletedTask) {
        const done: DownloadTask = justCompletedTask;
        const nextHistory: HistoryItem[] = [
          {
            id: done.id,
            url: done.url,
            title: done.title,
            thumbnail: done.thumbnail,
            qualityLabel: done.qualityLabel,
            platform: done.platform,
            targetDir: done.targetDir,
            filePath: done.filePath,
            completedAt: new Date().toLocaleString('fr-FR', {
              day: '2-digit',
              month: '2-digit',
              hour: '2-digit',
              minute: '2-digit'
            })
          },
          ...get(history)
        ];
        persistHistory(nextHistory);

        const remaining = get(tasks).filter((t) =>
          ['queued', 'downloading', 'paused', 'processing', 'merging', 'postprocessing'].includes(
            t.status
          )
        ).length;
        if (remaining === 0) {
          notifySystem(
            'Stellify — Téléchargements terminés',
            'Tous les fichiers de votre file sont prêts.'
          );
          if (sleepAfterQueue) {
            sleepAfterQueue = false;
            invoke('put_system_to_sleep').catch(() => {});
          }
        }
      }

      if (upd.status === 'error' && upd.errorMessage) {
        showToast(upd.errorMessage, 'error');
      }
    });
    })();

    return () => {
      window.removeEventListener('focus', checkClipboardOnFocus);
      unlisten?.();
    };
  });

  function dispatchSingleTask(
    targetUrl: string,
    title: string,
    thumbnail: string,
    playlistSubfolder: string | null,
    clipStart = '',
    clipEnd = '',
    overrideParams?: SavedTaskParams
  ) {
    const s = get(settings);
    const id = crypto.randomUUID();
    const p: SavedTaskParams = overrideParams ?? {
      playlistSubfolder,
      clipStart,
      clipEnd,
      quality: s.quality,
      container: s.container,
      codecPref: s.codecPref,
      audioFormat: s.audioFormat,
      audioBitrate: s.audioBitrate,
      embedSubtitles: s.embedSubtitles,
      subtitleLang: s.subtitleLang,
      sponsorblock: s.sponsorblock,
      embedChapters: s.embedChapters,
      splitChapters: s.splitChapters,
      filenameTemplate: s.filenameTemplate
    };

    const qLabel =
      p.quality === 'audio'
        ? `Audio ${p.audioFormat.toUpperCase()} (${p.audioBitrate})`
        : QUALITIES.find((q) => q.value === p.quality)?.label || p.quality;
    const plat = detectPlatform(targetUrl)?.name || 'Web';

    const newTask: DownloadTask = {
      id,
      url: targetUrl,
      title,
      thumbnail,
      qualityLabel: qLabel,
      platform: plat,
      status: 'queued',
      percent: 0,
      speed: 'En attente...',
      eta: '-',
      targetDir: s.outputDir,
      params: p
    };

    tasks.update((list) => [newTask, ...list]);

    if (title === targetUrl) {
      invoke<InspectResult>('inspect_url', {
        url: targetUrl,
        cookiesBrowser: s.cookiesBrowser,
        cookiesFilePath: s.cookiesFilePath || ''
      })
        .then((meta) => {
          tasks.update((list) =>
            list.map((t) =>
              t.id === id ? { ...t, title: meta.title, thumbnail: meta.thumbnail } : t
            )
          );
        })
        .catch(() => {});
    }

    invoke('enqueue_download', {
      req: {
        id,
        url: targetUrl,
        quality: p.quality,
        container: p.container,
        codecPref: p.codecPref,
        rateLimit: s.rateLimit,
        outputDir: s.outputDir,
        playlistSubfolder: p.playlistSubfolder,
        audioFormat: p.audioFormat,
        audioBitrate: p.audioBitrate,
        embedSubtitles: p.embedSubtitles,
        subtitleLang: p.subtitleLang,
        sponsorblock: p.sponsorblock,
        embedChapters: p.embedChapters,
        splitChapters: p.splitChapters,
        clipStart: p.clipStart,
        clipEnd: p.clipEnd,
        filenameTemplate: p.filenameTemplate,
        cookiesBrowser: s.cookiesBrowser,
        cookiesFilePath: s.cookiesFilePath || ''
      }
    }).catch((err) => {
      showToast(String(err), 'error');
    });
  }

  function handleRetryTask(task: DownloadTask) {
    tasks.update((list) => list.filter((t) => t.id !== task.id));
    dispatchSingleTask(
      task.url,
      task.title,
      task.thumbnail,
      task.params?.playlistSubfolder ?? null,
      task.params?.clipStart ?? '',
      task.params?.clipEnd ?? '',
      task.params
    );
    showToast('Nouvelle tentative lancée...', 'success');
  }

  function handleRedownload(item: HistoryItem) {
    activeTab = 'downloader';
    dispatchSingleTask(item.url, item.title, item.thumbnail, null);
    showToast('Téléchargement relancé !', 'success');
  }
</script>

<div class="window-frame">
  <Titlebar {activeTasksCount} />

  <main class="app-shell">
    <HeaderNav bind:activeTab {activeTasksCount} historyCount={$history.length} />

    {#if $toast}
      <div class="toast {$toast.type}" role="status">
        <Icon name={$toast.type === 'success' ? 'check' : 'alert'} size={16} />
        <span>{$toast.message}</span>
      </div>
    {/if}

    <MediaModal />

    {#if activeTab === 'downloader'}
      <DownloadForm bind:url bind:inspectData onDispatchTask={dispatchSingleTask} />
      <QueueList bind:sleepAfterQueue onRetryTask={handleRetryTask} onOpenSettings={() => (activeTab = 'settings')} />
    {:else if activeTab === 'history'}
      <HistoryView onRedownload={handleRedownload} />
    {:else}
      <SettingsView />
    {/if}
  </main>
</div>

<style>
  .window-frame {
    min-height: 100vh;
    display: flex;
    flex-direction: column;
    border: 1px solid var(--ctp-surface0);
    background: var(--ctp-base);
    color: var(--ctp-text);
  }

  .app-shell {
    width: 100%;
    max-width: 860px;
    margin: 0 auto;
    padding: 20px;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  .toast {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 11px 14px;
    border-radius: 11px;
    font-size: 0.83rem;
    font-weight: 600;
  }

  .toast.success {
    background: var(--ctp-green);
    color: var(--ctp-crust);
  }

  .toast.error {
    background: var(--ctp-red);
    color: var(--ctp-crust);
  }
</style>
