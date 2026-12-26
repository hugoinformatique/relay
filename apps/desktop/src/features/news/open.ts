/**
 * Écrans que le bouton « Essayer » sait ouvrir, par le nom écrit dans `releases/notes.json`. Un nom absent
 * d'ici n'a pas de bouton.
 */
import type { View } from "@/app/layout";
import { t } from "@/lib/text";

export interface Places {
  show: (view: View) => void;
  newSession: () => void;
}

/** Amène à une section d'écran, qui n'apparaît qu'une fois ses données lues. */
function reveal(title: string, tries = 40): void {
  const heading = [...document.querySelectorAll("main h2")].find(
    (element) => element.textContent === title,
  );
  if (heading) heading.scrollIntoView({ block: "start" });
  else if (tries > 0) setTimeout(() => reveal(title, tries - 1), 50);
}

const PLACES: Record<string, (places: Places) => void> = {
  "new-session": (places) => places.newSession(),
  settings: (places) => places.show({ kind: "settings" }),
  voice: (places) => {
    places.show({ kind: "settings" });
    reveal(t.voice.title);
  },
  usage: (places) => places.show({ kind: "usage" }),
  pulls: (places) => places.show({ kind: "pulls" }),
  issues: (places) => places.show({ kind: "pulls", tab: "issues" }),
  routines: (places) => places.show({ kind: "routines" }),
  today: (places) => places.show({ kind: "today" }),
  prompts: (places) => {
    places.show({ kind: "settings" });
    reveal(t.prompts.title);
  },
  library: (places) => places.show({ kind: "library" }),
  config: (places) => places.show({ kind: "config" }),
  services: (places) => places.show({ kind: "services" }),
};

export const destination = (name: string | undefined) =>
  name !== undefined && Object.hasOwn(PLACES, name) ? PLACES[name] : undefined;
