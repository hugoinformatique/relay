/**
 * Les réglages à changer quand Relay ouvre au public.
 * Un lien laissé à `null` n'apparaît pas sur la page : aucun bouton ne mène nulle part.
 */
export const site: {
  url: string | null;
  download: string | null;
  code: string | null;
  x: string | null;
} = {
  /** Adresse publique, par exemple "https://exemple.fr". Sans elle, la page reste hors des moteurs de recherche. */
  url: null,
  /** Page de téléchargement de l'app Mac. */
  download: null,
  /** Dépôt du code source. */
  code: null,
  /** Compte X où suivre le projet. */
  x: null,
};
