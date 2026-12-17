// Synthesises the built-in sounds as 16-bit mono WAV files. Deterministic, no dependencies:
//   node scripts/generate-sounds.mjs
// Output: src-tauri/resources/sounds/<id>.wav
import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const SAMPLE_RATE = 44_100;
const PEAK = 10 ** (-1 / 20); // -1 dBFS
const EDGE_FADE_SECONDS = 0.005;
const OUTPUT_DIR = join(dirname(fileURLToPath(import.meta.url)), '..', 'src-tauri', 'resources', 'sounds');

const TAU = 2 * Math.PI;

/** Frequency of a note, counted in semitones from A4 = 440 Hz. */
const note = (semitonesFromA4) => 440 * 2 ** (semitonesFromA4 / 12);
const C5 = note(3);
const E5 = note(7);
const G5 = note(10);
const C6 = note(15);

/** Linear attack, then exponential decay with the given time constant. */
function envelope(t, attack, decay) {
  return t < attack ? t / attack : Math.exp(-(t - attack) / decay);
}

/** A brass-like tone: harmonics with falling strength. */
function brass(phase, brightness) {
  let value = 0;
  for (let harmonic = 1; harmonic <= 8; harmonic += 1) {
    value += Math.sin(phase * harmonic) * brightness ** (harmonic - 1) / harmonic;
  }
  return value;
}

/** Band-limited square wave, the classic chiptune voice. */
function square(phase) {
  let value = 0;
  for (let harmonic = 1; harmonic <= 15; harmonic += 2) {
    value += Math.sin(phase * harmonic) / harmonic;
  }
  return value;
}

/** Renders `seconds` of audio; `voice(t)` returns the sample at time `t`. */
function render(seconds, voice) {
  const samples = new Float64Array(Math.round(seconds * SAMPLE_RATE));
  for (let i = 0; i < samples.length; i += 1) {
    samples[i] = voice(i / SAMPLE_RATE);
  }
  return samples;
}

/** A sequence of notes, each with its own start, length and pitch, rendered with `tone`. */
function sequence(seconds, notes, tone) {
  const phases = notes.map(() => 0);
  return render(seconds, (t) => {
    let value = 0;
    notes.forEach((n, index) => {
      if (t < n.start || t >= n.start + n.length) return;
      const local = t - n.start;
      const vibrato = n.vibrato ? 1 + 0.006 * Math.sin(TAU * 5.5 * local) * Math.min(1, local * 3) : 1;
      phases[index] += (TAU * n.frequency * vibrato) / SAMPLE_RATE;
      const release = Math.min(1, (n.start + n.length - t) / 0.04);
      value += tone(phases[index], local, n) * release * (n.gain ?? 1);
    });
    return value;
  });
}

const SOUNDS = {
  fanfare: () =>
    sequence(
      2.1,
      [
        { start: 0.0, length: 0.16, frequency: C5 },
        { start: 0.16, length: 0.16, frequency: E5 },
        { start: 0.32, length: 0.16, frequency: G5 },
        { start: 0.5, length: 1.6, frequency: C6, vibrato: true },
        { start: 0.5, length: 1.6, frequency: G5, gain: 0.5 },
        { start: 0.5, length: 1.6, frequency: E5, gain: 0.4 },
      ],
      (phase, t, n) => brass(phase, 0.72) * envelope(t, 0.025, n.length > 1 ? 1.1 : 0.4),
    ),

  tada: () =>
    sequence(
      1.9,
      [
        // "ta": a short pickup chord
        ...[note(-2), note(2), note(5)].map((frequency) => ({ start: 0, length: 0.12, frequency, gain: 0.6 })),
        // "da!": the big chord
        ...[note(-2), note(2), note(5), note(10)].map((frequency) => ({
          start: 0.18,
          length: 1.72,
          frequency,
          vibrato: true,
        })),
      ],
      (phase, t) => brass(phase, 0.6) * envelope(t, 0.012, 0.55),
    ),

  ding: () => {
    // A bell: inharmonic partials that fade at different speeds.
    const base = note(19); // E6
    const partials = [
      { ratio: 1, gain: 1, decay: 0.9 },
      { ratio: 2.76, gain: 0.45, decay: 0.35 },
      { ratio: 5.4, gain: 0.25, decay: 0.15 },
      { ratio: 8.93, gain: 0.12, decay: 0.08 },
    ];
    return render(1.6, (t) =>
      partials.reduce(
        (sum, p) => sum + Math.sin(TAU * base * p.ratio * t) * p.gain * envelope(t, 0.002, p.decay),
        0,
      ),
    );
  },

  levelup: () => {
    const steps = [3, 7, 10, 15, 19, 22, 27].map(note); // C5 E5 G5 C6 E6 G6 C7
    const stepLength = 0.065;
    const notes = steps.map((frequency, index) => ({
      start: index * stepLength,
      length: index === steps.length - 1 ? 0.5 : stepLength,
      frequency,
    }));
    return sequence(1.0, notes, (phase, t, n) => square(phase) * envelope(t, 0.004, n.length > 0.1 ? 0.25 : 1));
  },

  powerdown: () => {
    let phase = 0;
    return render(1.2, (t) => {
      const frequency = 880 * 2 ** (-3 * (t / 1.2)); // three octaves down
      phase += (TAU * frequency) / SAMPLE_RATE;
      const tremolo = 0.75 + 0.25 * Math.sin(TAU * 14 * t);
      return square(phase) * tremolo * envelope(t, 0.01, 0.6);
    });
  },

  boing: () => {
    let phase = 0;
    return render(0.9, (t) => {
      // A spring: the pitch wobbles and settles.
      const frequency = 180 * (1 + 0.7 * Math.exp(-5 * t) * Math.sin(TAU * 11 * t)) + 60 * Math.exp(-8 * t);
      phase += (TAU * frequency) / SAMPLE_RATE;
      return (Math.sin(phase) + 0.25 * Math.sin(2 * phase)) * envelope(t, 0.003, 0.3);
    });
  },
};

/** Scales to the target peak and fades the edges, so playback never clicks. */
function finish(samples) {
  const peak = samples.reduce((max, value) => Math.max(max, Math.abs(value)), 0);
  const gain = peak > 0 ? PEAK / peak : 0;
  const fade = Math.round(EDGE_FADE_SECONDS * SAMPLE_RATE);
  return samples.map((value, i) => value * gain * Math.min(1, i / fade, (samples.length - 1 - i) / fade));
}

function wav(samples) {
  const dataBytes = samples.length * 2;
  const buffer = Buffer.alloc(44 + dataBytes);
  buffer.write('RIFF', 0, 'ascii');
  buffer.writeUInt32LE(36 + dataBytes, 4);
  buffer.write('WAVE', 8, 'ascii');
  buffer.write('fmt ', 12, 'ascii');
  buffer.writeUInt32LE(16, 16); // chunk size
  buffer.writeUInt16LE(1, 20); // PCM
  buffer.writeUInt16LE(1, 22); // mono
  buffer.writeUInt32LE(SAMPLE_RATE, 24);
  buffer.writeUInt32LE(SAMPLE_RATE * 2, 28); // bytes per second
  buffer.writeUInt16LE(2, 32); // bytes per frame
  buffer.writeUInt16LE(16, 34); // bits per sample
  buffer.write('data', 36, 'ascii');
  buffer.writeUInt32LE(dataBytes, 40);
  samples.forEach((value, i) => {
    buffer.writeInt16LE(Math.round(Math.max(-1, Math.min(1, value)) * 32_767), 44 + i * 2);
  });
  return buffer;
}

mkdirSync(OUTPUT_DIR, { recursive: true });
for (const [id, synthesize] of Object.entries(SOUNDS)) {
  const file = join(OUTPUT_DIR, `${id}.wav`);
  writeFileSync(file, wav(finish(synthesize())));
  console.log(`${id}.wav`);
}
