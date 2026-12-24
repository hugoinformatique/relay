import type { ITheme } from "@xterm/xterm";

/** Couleurs ANSI lisibles (4,5:1 au moins) sur le fond de chaque thème. */
const LIGHT: ITheme = {
  background: "#fcfdfe",
  foreground: "#1b2128",
  cursor: "#2f5070",
  cursorAccent: "#fcfdfe",
  selectionBackground: "#cfdbe6",
  scrollbarSliderBackground: "#12171c2e",
  scrollbarSliderHoverBackground: "#12171c52",
  scrollbarSliderActiveBackground: "#12171c66",
  black: "#1b2128",
  red: "#ae3029",
  green: "#1f7550",
  yellow: "#8a5a00",
  blue: "#2a5d9c",
  magenta: "#8a3d84",
  cyan: "#116d7d",
  white: "#66707b",
  brightBlack: "#6a7480",
  brightRed: "#c23a32",
  brightGreen: "#237c56",
  brightYellow: "#8f6000",
  brightBlue: "#316bb0",
  brightMagenta: "#994893",
  brightCyan: "#157586",
  brightWhite: "#3a434d",
};

const DARK: ITheme = {
  background: "#15191d",
  foreground: "#dfe4e9",
  cursor: "#a6c3de",
  cursorAccent: "#15191d",
  selectionBackground: "#34475a",
  scrollbarSliderBackground: "#ffffff2e",
  scrollbarSliderHoverBackground: "#ffffff52",
  scrollbarSliderActiveBackground: "#ffffff66",
  black: "#2a3138",
  red: "#f08b83",
  green: "#6fc79d",
  yellow: "#dcac54",
  blue: "#84b1e6",
  magenta: "#d29bcd",
  cyan: "#6cc3d0",
  white: "#c9d0d7",
  brightBlack: "#87919c",
  brightRed: "#f7a49d",
  brightGreen: "#8bd8b2",
  brightYellow: "#eac078",
  brightBlue: "#a2c6f0",
  brightMagenta: "#e0b3dc",
  brightCyan: "#8dd6e1",
  brightWhite: "#f3f5f7",
};

export const dark = window.matchMedia?.("(prefers-color-scheme: dark)");
export const strong = window.matchMedia?.("(prefers-contrast: more)");

export function palette(): ITheme {
  return dark?.matches ? DARK : LIGHT;
}
