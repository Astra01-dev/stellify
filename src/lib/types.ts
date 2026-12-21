import type { DooiconName } from './icons';

export type TaskStatus =
  | 'queued'
  | 'downloading'
  | 'paused'
  | 'processing'
  | 'merging'
  | 'postprocessing'
  | 'completed'
  | 'error'
  | 'cancelled';

export type SubtitlesStatus = 'verified' | 'missing' | 'none';

export interface SavedTaskParams {
  playlistSubfolder: string | null;
  clipStart: string;
  clipEnd: string;
  quality: string;
  container: string;
  codecPref: string;
  audioFormat: string;
  audioBitrate: string;
  embedSubtitles: boolean;
  subtitleLang: string;
  sponsorblock: boolean;
  embedChapters: boolean;
  splitChapters: boolean;
  filenameTemplate: string;
}

export interface DownloadTask {
  id: string;
  url: string;
  title: string;
  thumbnail: string;
  qualityLabel: string;
  platform: string;
  status: TaskStatus;
  percent: number;
  speed: string;
  eta: string;
  errorMessage?: string;
  targetDir: string;
  filePath?: string;
  indeterminate?: boolean;
  downloadedBytes?: number;
  subtitlesStatus?: SubtitlesStatus;
  params?: SavedTaskParams;
}

export interface HistoryItem {
  id: string;
  url: string;
  title: string;
  thumbnail: string;
  qualityLabel: string;
  platform: string;
  targetDir: string;
  filePath?: string;
  completedAt: string;
}

export interface TaskUpdatePayload {
  id: string;
  status: TaskStatus;
  percent: number;
  speed: string;
  eta: string;
  errorMessage?: string;
  filePath?: string;
  indeterminate?: boolean;
  downloadedBytes?: number;
  subtitlesStatus?: SubtitlesStatus;
}

export interface PlaylistEntry {
  id: string;
  title: string;
  url: string;
  duration: string;
  thumbnail: string;
}

export interface InspectResult {
  isPlaylist: boolean;
  title: string;
  uploader: string;
  thumbnail: string;
  duration: string;
  entries: PlaylistEntry[];
}

export interface AppSettings {
  quality: string;
  container: string;
  codecPref: string;
  rateLimit: string;
  maxConcurrent: number;
  outputDir: string;
  audioFormat: string;
  audioBitrate: string;
  embedSubtitles: boolean;
  subtitleLang: string;
  sponsorblock: boolean;
  embedChapters: boolean;
  splitChapters: boolean;
  filenameTemplate: string;
  autoClipboard: boolean;
  cookiesBrowser: string;
  cookiesFilePath: string;
}

export const QUALITIES = [
  { value: 'best', label: 'Meilleure qualité (Auto)' },
  { value: '2160', label: '4K Ultra HD (2160p)' },
  { value: '1440', label: '2K QHD (1440p)' },
  { value: '1080', label: 'Full HD (1080p)' },
  { value: '720', label: 'HD (720p)' },
  { value: '480', label: 'Standard (480p)' },
  { value: '360', label: 'Basse qualité (360p)' },
  { value: 'worst', label: 'Économie de données (144p)' },
  { value: 'audio', label: 'Audio uniquement' }
];

export const PRESETS: { id: string; label: string; desc: string; icon: DooiconName }[] = [
  { id: 'music', label: 'Musique / Podcast', desc: 'MP3 320k', icon: 'music' },
  { id: 'mobile', label: 'Mobile / WhatsApp', desc: 'MP4 720p', icon: 'mobile' },
  { id: 'archive', label: 'Montage / Archive', desc: 'MKV 1080p', icon: 'film' },
  { id: 'eco', label: 'Éco Data', desc: '480p • 1Mo/s', icon: 'bolt' }
];
