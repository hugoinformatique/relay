/** La nuit de la démonstration, sans rien de la page : une minute donne un état. */

/** 22:40, en minutes depuis minuit. */
const START = 22 * 60 + 40;
/** Jusqu'à 07:00. */
export const LENGTH = 500;

const CLOSING = [25, 45] as const;
const OPENING = [476, 494] as const;

/** Ce que fait le serveur, à la minute où il le commence. */
export const STEPS = [
  { at: 0, text: "Lit les horaires du site" },
  { at: 72, text: "Ajoute le samedi matin" },
  { at: 217, text: "Corrige les tests" },
  { at: 371, text: "Fait passer les 12 tests" },
  { at: 495, text: "Lance deux relectures" },
] as const;

/** La lecture seule : temps écoulé (ms) et minute de la nuit. Les gestes du couvercle prennent plus de place. */
const PLAYBACK = [
  [0, 0],
  [900, CLOSING[0]],
  [2300, CLOSING[1]],
  [8200, OPENING[0]],
  [9600, OPENING[1]],
  [9900, LENGTH],
] as const;
export const DURATION = PLAYBACK[PLAYBACK.length - 1][0];

const clamp = (value: number) => Math.min(1, Math.max(0, value));

function smooth(from: number, to: number, value: number) {
  const t = clamp((value - from) / (to - from));
  return t * t * (3 - 2 * t);
}

export function clock(minute: number) {
  const total = (START + Math.round(minute)) % 1440;
  return [Math.floor(total / 60), total % 60].map((part) => String(part).padStart(2, "0")).join(":");
}

export function nightAt(minute: number) {
  const lid = smooth(...CLOSING, minute) * (1 - smooth(...OPENING, minute));
  return {
    /** 0 ouvert, 1 fermé. */
    lid,
    /** Le Mac perd le serveur dès que le couvercle est presque fermé. */
    connected: lid < 0.85,
    night: smooth(15, 95, minute),
    dawn: smooth(390, 492, minute),
    morning: minute > LENGTH / 2,
    steps: STEPS.filter((step) => step.at <= minute).length,
  };
}

/** La minute à afficher après `elapsed` millisecondes de lecture. */
export function minuteAt(elapsed: number) {
  for (let i = 1; i < PLAYBACK.length; i++) {
    const [fromTime, from] = PLAYBACK[i - 1];
    const [toTime, to] = PLAYBACK[i];
    if (elapsed <= toTime) return from + ((to - from) * Math.max(0, elapsed - fromTime)) / (toTime - fromTime);
  }
  return LENGTH;
}

/** L'inverse, pour reprendre la lecture là où la réglette a été laissée. */
export function elapsedAt(minute: number) {
  for (let i = 1; i < PLAYBACK.length; i++) {
    const [fromTime, from] = PLAYBACK[i - 1];
    const [toTime, to] = PLAYBACK[i];
    if (minute <= to) return fromTime + ((toTime - fromTime) * Math.max(0, minute - from)) / (to - from);
  }
  return DURATION;
}
