import { writable } from 'svelte/store';
import { invoke } from '@tauri-apps/api/core';
import type { CatppuccinFlavor } from '../themes';
import type { AppSettings, DownloadTask, HistoryItem } from '../types';

export const currentTheme = writable<CatppuccinFlavor>('mocha');
export const tasks = writable<DownloadTask[]>([]);
export const history = writable<HistoryItem[]>([]);
export const toast = writable<{ message: string; type: 'success' | 'error' } | null>(null);
export const previewMedia = writable<{ title: string; src: string; isAudio: boolean } | null>(null);

export const settings = writable<AppSettings>({
  quality: '1080',
  container: 'mp4',
  codecPref: 'modern',
  rateLimit: '',
  maxConcurrent: 5,
  outputDir: '',
  audioFormat: 'mp3',
  audioBitrate: '192K',
  embedSubtitles: false,
  subtitleLang: 'fr',
  sponsorblock: true,
  embedChapters: true,
  splitChapters: false,
  filenameTemplate: '%(title)s (%(quality)s)',
  autoClipboard: true,
  cookiesBrowser: 'none',
  cookiesFilePath: ''
});

let toastTimer: ReturnType<typeof setTimeout> | null = null;

export function showToast(message: string, type: 'success' | 'error') {
  const clean = message.replace(/^\[ACTION:[A-Z_]+\]\s*/, '');
  toast.set({ message: clean, type });
  if (toastTimer) clearTimeout(toastTimer);
  toastTimer = setTimeout(() => {
    toast.set(null);
  }, 5500);
}

export function applyTheme(theme: CatppuccinFlavor) {
  currentTheme.set(theme);
  document.documentElement.setAttribute('data-theme', theme);
  localStorage.setItem('ytdlp_theme', theme);
}

export function persistHistory(items: HistoryItem[]) {
  history.set(items);
  localStorage.setItem('ytdlp_history', JSON.stringify(items.slice(0, 200)));
}

export function persistSettings(s: AppSettings) {
  settings.set(s);
  localStorage.setItem('ytdlp_default_quality', s.quality);
  localStorage.setItem('ytdlp_container', s.container);
  localStorage.setItem('ytdlp_codec_pref', s.codecPref);
  localStorage.setItem('ytdlp_rate_limit', s.rateLimit);
  localStorage.setItem('ytdlp_max_concurrent', String(s.maxConcurrent));
  localStorage.setItem('ytdlp_output_dir', s.outputDir);
  localStorage.setItem('ytdlp_audio_format', s.audioFormat);
  localStorage.setItem('ytdlp_audio_bitrate', s.audioBitrate);
  localStorage.setItem('ytdlp_sub_lang', s.subtitleLang);
  localStorage.setItem('ytdlp_sponsorblock', String(s.sponsorblock));
  localStorage.setItem('ytdlp_embed_chapters', String(s.embedChapters));
  localStorage.setItem('ytdlp_filename_tpl', s.filenameTemplate);
  localStorage.setItem('ytdlp_auto_clipboard', String(s.autoClipboard));
  localStorage.setItem('ytdlp_cookies_browser', s.cookiesBrowser);
  localStorage.setItem('ytdlp_cookies_file', s.cookiesFilePath);
  localStorage.setItem('ytdlp_cookies_file', s.cookiesFilePath);
  invoke('set_max_concurrent', { max: Number(s.maxConcurrent) }).catch(() => {});
}

export function loadInitialState(defaultDownloadDir: string): AppSettings {
  const savedTheme = (localStorage.getItem('ytdlp_theme') as CatppuccinFlavor) || 'mocha';
  applyTheme(savedTheme);

  try {
    const rawHist = localStorage.getItem('ytdlp_history');
    if (rawHist) history.set(JSON.parse(rawHist));
  } catch {}

  const loaded: AppSettings = {
    quality: localStorage.getItem('ytdlp_default_quality') || '1080',
    container: localStorage.getItem('ytdlp_container') || 'mp4',
    codecPref: localStorage.getItem('ytdlp_codec_pref') || 'modern',
    rateLimit: localStorage.getItem('ytdlp_rate_limit') || '',
    maxConcurrent: Number(localStorage.getItem('ytdlp_max_concurrent') || '5'),
    outputDir: localStorage.getItem('ytdlp_output_dir') || defaultDownloadDir,
    audioFormat: localStorage.getItem('ytdlp_audio_format') || 'mp3',
    audioBitrate: localStorage.getItem('ytdlp_audio_bitrate') || '192K',
    embedSubtitles: false,
    subtitleLang: localStorage.getItem('ytdlp_sub_lang') || 'fr',
    sponsorblock: (localStorage.getItem('ytdlp_sponsorblock') ?? 'true') === 'true',
    embedChapters: (localStorage.getItem('ytdlp_embed_chapters') ?? 'true') === 'true',
    splitChapters: false,
    filenameTemplate: localStorage.getItem('ytdlp_filename_tpl') || '%(title)s (%(quality)s)',
    autoClipboard: (localStorage.getItem('ytdlp_auto_clipboard') ?? 'true') === 'true',
    cookiesBrowser: localStorage.getItem('ytdlp_cookies_browser') || 'none',
    cookiesFilePath: localStorage.getItem('ytdlp_cookies_file') || ''
  };

  settings.set(loaded);
  return loaded;
}
