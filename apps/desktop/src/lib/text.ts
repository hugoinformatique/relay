import { fr } from "./fr";

/** Forme de tout catalogue : une traduction doit fournir les mêmes entrées. */
export type Catalogue = typeof fr;

/** Textes de l'interface. Le français est la seule langue de cette version. */
export const t: Catalogue = fr;
