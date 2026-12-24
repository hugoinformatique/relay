/*
 * Comment la dernière action est arrivée. Au clavier, rien ne s'anime ; à la souris, une fenêtre sort
 * du bouton touché. Safari ne donne pas le focus à un bouton cliqué : il faut noter l'appui.
 */
let byKey = false;
let pressed: { element: Element; box: DOMRect; at: number } | undefined;

/** À la souris, l'anneau de focus disparaît ; il revient dès que le clavier sert à se déplacer. */
const pointing = (on: boolean) => document.documentElement.toggleAttribute("data-pointer", on);
const editable = (target: EventTarget | null) =>
  target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement;

pointing(true);

window.addEventListener(
  "keydown",
  (event) => {
    byKey = true;
    // Écrire dans un champ n'est pas s'y déplacer.
    if (event.key === "Tab" || event.metaKey || event.ctrlKey || !editable(event.target))
      pointing(false);
  },
  { capture: true },
);
window.addEventListener(
  "pointerdown",
  (event) => {
    byKey = false;
    pointing(true);
    const element =
      event.target instanceof Element && event.target.closest("button, [role=menuitem]");
    pressed = element
      ? { element, box: element.getBoundingClientRect(), at: performance.now() }
      : undefined;
  },
  { capture: true },
);

export const cameByKey = () => byKey;

/** Le bouton qui vient d'être touché, et la place qu'il occupait. */
export const lastPress = () =>
  pressed && performance.now() - pressed.at < 1500 && !byKey ? pressed : undefined;
