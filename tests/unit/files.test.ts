import { describe, expect, it } from 'vitest';
import { AUDIO_EXTENSIONS, AUDIO_FORMAT_LIST, fileName, isAudioFile } from '../../src/lib/files';

describe('fileName', () => {
  it.each([
    ['C:\\Users\\me\\Music\\song.mp3', 'song.mp3'],
    ['/home/me/sounds/ding.wav', 'ding.wav'],
    ['relative/mixed\\path.ogg', 'path.ogg'],
    ['plain.flac', 'plain.flac'],
  ])('takes the last segment of %s', (path, expected) => {
    expect(fileName(path)).toBe(expected);
  });
});

describe('isAudioFile', () => {
  it.each(AUDIO_EXTENSIONS)('accepts .%s files', (extension) => {
    expect(isAudioFile(`/music/track.${extension}`)).toBe(true);
  });

  it('ignores the case of the extension', () => {
    expect(isAudioFile('C:\\Music\\LOUD.MP3')).toBe(true);
  });

  it.each(['/docs/readme.txt', '/music/noextension', '/music/.mp3', 'C:\\folder.mp3\\file'])(
    'rejects %s',
    (path) => {
      expect(isAudioFile(path)).toBe(false);
    },
  );
});

describe('AUDIO_FORMAT_LIST', () => {
  it('lists all formats in German', () => {
    expect(AUDIO_FORMAT_LIST).toBe('MP3, WAV, FLAC, OGG und M4A');
  });
});
