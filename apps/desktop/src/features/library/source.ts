/**
 * Dépôt désigné par une saisie : une adresse GitHub ou skills.sh, une commande d'installation
 * copiée d'un site, ou « auteur/dépôt ». `null` si c'est une simple recherche.
 */
export function sourceOf(input: string): string | null {
  const place = input
    .trim()
    .replace(/^npx\s+(?:--?\S+\s+)*skills(?:@\S+)?\s+add\s+/, "")
    .replace(/^(?:https?:\/\/)?(?:www\.)?(?:github\.com|skills\.sh)\//i, "")
    .replace(/^git@github\.com:/i, "");
  const [, owner, name] = /^([\w-]+)\/([\w.-]+?)(?:\.git)?(?:[/?#@\s].*)?$/.exec(place) ?? [];
  return owner && name && !/^\.+$/.test(name) ? `${owner}/${name}` : null;
}
