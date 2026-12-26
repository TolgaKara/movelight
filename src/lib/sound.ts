// Short sounds, made on the spot so that no files are needed.

export type Sound = "move" | "capture" | "check" | "right" | "wrong";

let enabled = true;
let context: AudioContext | undefined;

export function enableSound(on: boolean): void {
  enabled = on;
}

export function playSound(sound: Sound): void {
  if (!enabled || typeof AudioContext === "undefined") return;
  context ??= new AudioContext();
  void context.resume();
  const audio = context;
  const sounds: Record<Sound, () => void> = {
    move: () => {
      knock(audio, 0, 420, 0.5);
    },
    capture: () => {
      knock(audio, 0, 560, 0.55);
      knock(audio, 0.055, 330, 0.5);
    },
    check: () => {
      knock(audio, 0, 420, 0.5);
      tone(audio, 0.04, 880, 0.12);
    },
    right: () => {
      tone(audio, 0, 660, 0.1);
      tone(audio, 0.09, 990, 0.16);
    },
    wrong: () => {
      tone(audio, 0, 196, 0.2);
    },
  };
  sounds[sound]();
}

/** The sound of a move, read from its notation. */
export function playMove(san: string): void {
  if (/[+#]$/.test(san)) playSound("check");
  else playSound(san.includes("x") ? "capture" : "move");
}

/** Wood on wood: a short burst of noise around one frequency. */
function knock(audio: AudioContext, delay: number, frequency: number, volume: number) {
  const length = 0.07;
  const buffer = audio.createBuffer(1, audio.sampleRate * length, audio.sampleRate);
  const samples = buffer.getChannelData(0);
  for (let index = 0; index < samples.length; index += 1) {
    const fade = (1 - index / samples.length) ** 3;
    samples[index] = (Math.random() * 2 - 1) * fade;
  }
  const source = new AudioBufferSourceNode(audio, { buffer });
  const filter = new BiquadFilterNode(audio, { type: "bandpass", frequency, Q: 1.4 });
  source
    .connect(filter)
    .connect(new GainNode(audio, { gain: volume }))
    .connect(audio.destination);
  source.start(audio.currentTime + delay);
}

function tone(audio: AudioContext, delay: number, frequency: number, length: number) {
  const start = audio.currentTime + delay;
  const oscillator = new OscillatorNode(audio, { type: "triangle", frequency });
  const gain = new GainNode(audio, { gain: 0 });
  gain.gain.setValueAtTime(0, start);
  gain.gain.linearRampToValueAtTime(0.16, start + 0.01);
  gain.gain.exponentialRampToValueAtTime(0.001, start + length);
  oscillator.connect(gain).connect(audio.destination);
  oscillator.start(start);
  oscillator.stop(start + length);
}
