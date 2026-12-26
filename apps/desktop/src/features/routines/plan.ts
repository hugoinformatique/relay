/** Réglage prérempli demandé depuis un autre écran : la vue des tâches le lit en s'ouvrant. */
export interface Preset {
  name?: string;
  text?: string;
  cwd?: string;
}

let wanted: Preset | undefined;

export const plan = (preset: Preset): void => {
  wanted = preset;
};
export const planned = (): Preset | undefined => wanted;
export const forget = (): void => {
  wanted = undefined;
};
