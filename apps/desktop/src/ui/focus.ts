/** Élément qui a demandé le focus alors qu'une fenêtre le retenait encore. */
let claimed: HTMLElement | undefined;

/** Donne le focus à un élément, ou le lui réserve pour la fermeture de la fenêtre ouverte. */
export function claimFocus(element: HTMLElement | undefined): void {
  if (!element) return;
  element.focus();
  claimed = element;
  // Une fenêtre fermée au même instant rend le focus une image plus tard : la demande l'emporte.
  const insist = () => {
    const held = document.activeElement === element || document.querySelector("[role=dialog]");
    if (claimed === element && element.isConnected && !held) element.focus();
  };
  requestAnimationFrame(() => requestAnimationFrame(insist));
}

/** Une fenêtre s'ouvre : les demandes précédentes ne comptent plus. */
export function dropClaim(): void {
  claimed = undefined;
}

/** Élément auquel rendre le focus à la fermeture. `true` laisse la bibliothèque choisir. */
export function focusAfter(
  popup: HTMLElement | null,
  before: Element | null,
): HTMLElement | boolean {
  const now = document.activeElement;
  if (now && now !== document.body && !popup?.contains(now)) return false;
  if (claimed?.isConnected) return claimed;
  return before instanceof HTMLElement && before !== document.body && before.isConnected
    ? before
    : true;
}
