export interface PlatformBadge {
  name: string;
  color: string;
}

export function detectPlatform(rawUrl: string): PlatformBadge | null {
  const u = rawUrl.trim().toLowerCase();
  if (!u.startsWith('http://') && !u.startsWith('https://')) return null;

  if (u.includes('youtube.com') || u.includes('youtu.be')) {
    return { name: 'YouTube', color: '#f38ba8' };
  }
  if (u.includes('tiktok.com')) {
    return { name: 'TikTok', color: '#94e2d5' };
  }
  if (u.includes('twitter.com') || u.includes('x.com')) {
    return { name: 'X / Twitter', color: '#89b4fa' };
  }
  if (u.includes('instagram.com')) {
    return { name: 'Instagram', color: '#f5c2e7' };
  }
  if (u.includes('soundcloud.com')) {
    return { name: 'SoundCloud', color: '#fab387' };
  }
  if (u.includes('twitch.tv')) {
    return { name: 'Twitch', color: '#cba6f7' };
  }
  if (u.includes('facebook.com') || u.includes('fb.watch')) {
    return { name: 'Facebook', color: '#74c7ec' };
  }
  if (u.includes('vimeo.com')) {
    return { name: 'Vimeo', color: '#89dceb' };
  }
  if (u.includes('reddit.com') || u.includes('redd.it')) {
    return { name: 'Reddit', color: '#eba0ac' };
  }
  return { name: 'Web (yt-dlp)', color: '#a6e3a1' };
}
