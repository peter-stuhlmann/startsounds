/** Audio formats the backend can play (design doc, A3). */
export const AUDIO_EXTENSIONS = ['mp3', 'wav', 'flac', 'ogg', 'm4a'] as const;

const AUDIO_EXTENSION_SET: ReadonlySet<string> = new Set(AUDIO_EXTENSIONS);

/** Human-readable list for messages: "MP3, WAV, FLAC, OGG und M4A". */
export const AUDIO_FORMAT_LIST = new Intl.ListFormat('de', { type: 'conjunction' }).format(
  AUDIO_EXTENSIONS.map((extension) => extension.toUpperCase()),
);

/** Last path segment; works for both `/` and `\` separators. */
export function fileName(path: string): string {
  return path.slice(Math.max(path.lastIndexOf('/'), path.lastIndexOf('\\')) + 1);
}

export function isAudioFile(path: string): boolean {
  const name = fileName(path);
  const dot = name.lastIndexOf('.');
  return dot > 0 && AUDIO_EXTENSION_SET.has(name.slice(dot + 1).toLowerCase());
}
