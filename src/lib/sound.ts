// Short sounds, calculated on the spot so that no files are needed. All of them are struck
// wooden bars, like the ones of a xylophone. A short ring is a knock, a long one a note.

export type Sound = "move" | "capture" | "check" | "right" | "wrong";

interface Strike {
  /** In seconds. */
  at: number;
  /** In hertz. */
  pitch: number;
  /** How long it takes until the bar is nearly silent, in seconds. */
  ring: number;
}

export const SOUNDS: Record<Sound, readonly Strike[]> = {
  move: [{ at: 0, pitch: 430, ring: 0.11 }],
  capture: [
    { at: 0, pitch: 560, ring: 0.09 },
    { at: 0.07, pitch: 340, ring: 0.13 },
  ],
  check: [
    { at: 0, pitch: 430, ring: 0.1 },
    { at: 0.09, pitch: 880, ring: 0.35 },
  ],
  right: [
    { at: 0, pitch: 660, ring: 0.25 },
    { at: 0.11, pitch: 990, ring: 0.45 },
  ],
  wrong: [
    { at: 0, pitch: 300, ring: 0.22 },
    { at: 0.13, pitch: 225, ring: 0.32 },
  ],
};

/** What rings along with the pitch of a bar: how much higher, how loud, how long. */
const OVERTONES = [
  { ratio: 1, level: 1, ring: 1 },
  { ratio: 3, level: 0.45, ring: 0.5 },
  { ratio: 6.1, level: 0.25, ring: 0.25 },
];
const LOUDEST = 0.85;
/** An open audio output keeps the computer awake, so it is closed after a while. */
const IDLE = 20_000;

let enabled = true;
let context: AudioContext | undefined;
let idle: ReturnType<typeof setTimeout> | undefined;
const buffers = new Map<Sound, AudioBuffer>();

export function enableSound(on: boolean): void {
  enabled = on;
}

export function playSound(sound: Sound): void {
  if (!enabled || typeof AudioContext === "undefined") return;
  const audio = (context ??= new AudioContext());
  clearTimeout(idle);
  idle = setTimeout(() => void audio.suspend(), IDLE);
  void audio.resume();
  let buffer = buffers.get(sound);
  if (!buffer) {
    const samples = strike(SOUNDS[sound], audio.sampleRate);
    buffer = audio.createBuffer(1, samples.length, audio.sampleRate);
    buffer.copyToChannel(samples, 0);
    buffers.set(sound, buffer);
  }
  const source = new AudioBufferSourceNode(audio, { buffer });
  source.connect(audio.destination);
  source.start();
}

/** The sound of a move, read from its notation. */
export function playMove(san: string): void {
  if (/[+#]$/.test(san)) playSound("check");
  else playSound(san.includes("x") ? "capture" : "move");
}

/** Calculates the sound of these strikes, as loud as it can be without distortion. */
export function strike(strikes: readonly Strike[], rate: number) {
  const seconds = Math.max(...strikes.map(({ at, ring }) => at + ring));
  const samples = new Float32Array(Math.ceil(seconds * rate));
  for (const { at, pitch, ring } of strikes) {
    const start = Math.round(at * rate);
    const length = Math.min(Math.round(ring * rate), samples.length - start);
    for (let index = 0; index < length; index += 1) {
      const time = index / rate;
      // The first millisecond swells and the end fades, so that nothing crackles.
      const envelope = Math.min(1, time / 0.001) * (1 - index / length);
      let value = 0;
      for (const overtone of OVERTONES) {
        const decay = Math.exp((-5 * time) / (ring * overtone.ring));
        const angle = 2 * Math.PI * pitch * overtone.ratio * time;
        value += overtone.level * decay * Math.sin(angle);
      }
      samples[start + index] = (samples[start + index] ?? 0) + value * envelope;
    }
  }
  const peak = samples.reduce((most, value) => Math.max(most, Math.abs(value)), 0);
  return samples.map((value) => (value / peak) * LOUDEST);
}
