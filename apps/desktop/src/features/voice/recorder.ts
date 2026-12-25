import { Failure } from "@/lib/transport";

/** Ce que tous les services de transcription savent lire : mono, 16 bits, 16 kHz. */
const RATE = 16_000;
const FRAME = 2048;
/** L'agent accepte six minutes. S'arrêter avant évite de perdre un long message. */
export const LONGEST_MS = 5 * 60_000;

export interface Recording {
  /** Volume de l'instant, entre 0 et 1. */
  level: () => number;
  /** Ferme le micro et rend l'enregistrement, en WAV et en base64. */
  stop: () => Promise<string>;
  cancel: () => void;
}

function refusal(error: unknown): Failure {
  const name = error instanceof Error ? error.name : "";
  const detail = error instanceof Error ? `${name}: ${error.message}` : undefined;
  if (name === "NotAllowedError" || name === "SecurityError") return new Failure("mic_denied");
  if (name === "NotFoundError") return new Failure("mic_missing");
  return new Failure("mic_failed", detail);
}

/** Fichier WAV : 44 octets d'en-tête, puis les échantillons. */
export function wav(samples: Float32Array): Uint8Array {
  const file = new DataView(new ArrayBuffer(44 + samples.length * 2));
  const word = (at: number, text: string) =>
    [...text].forEach((letter, index) => file.setUint8(at + index, letter.charCodeAt(0)));
  word(0, "RIFF");
  file.setUint32(4, 36 + samples.length * 2, true);
  word(8, "WAVEfmt ");
  file.setUint32(16, 16, true);
  file.setUint16(20, 1, true);
  file.setUint16(22, 1, true);
  file.setUint32(24, RATE, true);
  file.setUint32(28, RATE * 2, true);
  file.setUint16(32, 2, true);
  file.setUint16(34, 16, true);
  word(36, "data");
  file.setUint32(40, samples.length * 2, true);
  samples.forEach((sample, index) =>
    file.setInt16(44 + index * 2, Math.round(Math.max(-1, Math.min(1, sample)) * 32767), true),
  );
  return new Uint8Array(file.buffer);
}

export function base64(bytes: Uint8Array): string {
  let text = "";
  // Par tranches : une fonction n'accepte pas des millions d'arguments.
  for (let at = 0; at < bytes.length; at += 0x8000) {
    text += String.fromCharCode(...bytes.subarray(at, at + 0x8000));
  }
  return btoa(text);
}

async function resample(frames: Float32Array[], rate: number): Promise<Float32Array> {
  const length = frames.length * FRAME;
  if (length === 0) return new Float32Array();
  const offline = new OfflineAudioContext(1, Math.ceil((length * RATE) / rate), RATE);
  const buffer = offline.createBuffer(1, length, rate);
  const channel = buffer.getChannelData(0);
  frames.forEach((frame, index) => channel.set(frame, index * FRAME));
  const source = offline.createBufferSource();
  source.buffer = buffer;
  source.connect(offline.destination);
  source.start();
  return (await offline.startRendering()).getChannelData(0);
}

/** Ouvre le micro. macOS demande l'autorisation la première fois. */
export async function record(): Promise<Recording> {
  // Absent quand macOS ne reconnaît pas à l'app le droit de demander le micro.
  const devices = navigator.mediaDevices as MediaDevices | undefined;
  if (!devices) throw new Failure("mic_denied");
  // Avant toute attente : WebKit ne démarre le son que dans la foulée d'un geste.
  const context = new AudioContext();
  void context.resume();
  let stream: MediaStream | undefined;
  const close = () => {
    stream?.getTracks().forEach((track) => track.stop());
    void context.close();
  };
  try {
    stream = await devices.getUserMedia({
      audio: { channelCount: 1, echoCancellation: true, noiseSuppression: true },
    });
    const source = context.createMediaStreamSource(stream);
    // Obsolète mais présent partout. Son remplaçant charge un fichier que WebKit refuse dans une app.

    const tap = context.createScriptProcessor(FRAME, 1, 1);
    const frames: Float32Array[] = [];
    let level = 0;

    tap.onaudioprocess = ({ inputBuffer }) => {
      const frame = inputBuffer.getChannelData(0).slice();
      frames.push(frame);
      const power = frame.reduce((sum, sample) => sum + sample * sample, 0) / frame.length;
      // Une voix posée tient entre -50 et -15 décibels.
      level = Math.max(0, Math.min(1, (10 * Math.log10(power + 1e-9) + 50) / 35));
    };
    source.connect(tap);
    // Sans sortie, le nœud ne tourne pas. Il n'y écrit rien : aucun retour dans les haut-parleurs.
    tap.connect(context.destination);
    const end = () => {
      source.disconnect();
      tap.disconnect();
      close();
    };
    return {
      level: () => level,
      stop: async () => {
        end();
        return base64(wav(await resample(frames, context.sampleRate)));
      },
      cancel: end,
    };
  } catch (error) {
    close();
    throw refusal(error);
  }
}
