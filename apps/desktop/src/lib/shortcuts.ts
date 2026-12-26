const MAC = navigator.userAgent.includes("Mac");

/** Raccourcis de l'app, valables même quand le terminal a le focus. */
const COMBOS = {
  k: "palette",
  t: "terminal",
  n: "session",
  w: "close",
  f: "find",
  b: "sidebar",
  i: "inspector",
  j: "mode",
  d: "dictate",
  ",": "settings",
} as const;

export type Shortcut =
  (typeof COMBOS)[keyof typeof COMBOS] | "search" | "previous" | "next" | `tab-${number}`;

/** Sur Mac : ⌘. Ailleurs : Ctrl+Maj, car le terminal a besoin de Ctrl. */
export function isAppShortcut(event: KeyboardEvent): Shortcut | null {
  // Partout, comme dans un navigateur. Les crochets sont hors d'atteinte sur un clavier AZERTY.
  if (event.key === "Tab" && event.ctrlKey && !event.metaKey && !event.altKey) {
    if (event.type !== "keydown") return null;
    return event.shiftKey ? "previous" : "next";
  }
  const held = MAC
    ? event.metaKey && !event.ctrlKey && !event.altKey
    : event.ctrlKey && event.shiftKey && !event.altKey;
  if (!held || event.type !== "keydown") return null;
  // Les chiffres d'un clavier AZERTY demandent Maj : la touche physique fait foi.
  const digit = /^Digit([1-9])$/.exec(event.code);
  if (digit) return `tab-${Number(digit[1])}`;
  const key = event.key.toLowerCase();
  // Ailleurs que sur Mac, Maj fait déjà partie de tous les raccourcis : ⌘K y suffit.
  if (MAC && event.shiftKey && key === "f") return "search";
  return key in COMBOS ? COMBOS[key as keyof typeof COMBOS] : null;
}
