import { plural } from "./plural";

const list = new Intl.ListFormat("fr-FR", { type: "conjunction" });

/** « d’OpenAI », « de Mistral AI ». */
const of = (name: string) => (/^[aeiouy]/i.test(name) ? `d’${name}` : `de ${name}`);

/** Textes de l'état des fournisseurs d'IA. */
export const services = {
  title: "État des services",
  loading: "Lecture des pages de statut",
  offline: "Relay saura quels outils suivre dès le retour du serveur.",
  refresh: "Relire maintenant",
  readAt: (when: string) => `Lu ${when}`,

  verdict: {
    failing: (vendors: string[]) =>
      vendors.length === 1
        ? `${vendors[0]} annonce un incident`
        : `${list.format(vendors)} annoncent un incident`,
    failingBody:
      "Si un outil répond mal en ce moment, cela vient sans doute de là. Votre serveur n’y est pour rien.",
    calm: "Vos fournisseurs n’annoncent aucune panne",
    calmBody:
      "Si un outil ne répond plus, regardez d’abord de votre côté : compte déconnecté, limite atteinte, serveur hors ligne. Une panne toute récente peut aussi ne pas être encore annoncée.",
    watch: "Aucune panne en cours sur vos outils",
    watchBody: "Un fournisseur garde pourtant un point ouvert, décrit ci-dessous.",
    partial: (names: string[]) =>
      names.length === 1
        ? `L’état ${of(names[0] ?? "")} n’a pas pu être lu`
        : `L’état de ${list.format(names)} n’a pas pu être lu`,
    partialBody: "Les autres fournisseurs n’annoncent aucune panne. Relay réessaie de lui-même.",
    unknown: "Les pages de statut ne répondent pas",
    unknownBody: "Vérifiez la connexion Internet de ce Mac, puis relisez l’état.",
  },

  yours: "Vos outils",
  others: "Les autres outils",
  apart: "À consulter en ligne",
  apartBody: "Relay ne sait pas lire l’état de ces fournisseurs.",
  noPage: "Aucune page publiée",
  page: "Page officielle",
  openPage: (name: string) => `Ouvrir la page de statut ${of(name)}`,

  levels: {
    operational: "Fonctionne normalement",
    maintenance: "En maintenance",
    degraded: "Perturbé",
    partial_outage: "Panne partielle",
    major_outage: "Panne générale",
    unknown: "État inconnu",
  },
  recovering: "Rétabli, sous surveillance",
  phases: {
    investigating: "Cause recherchée.",
    identified: "Cause trouvée, correction en cours.",
    monitoring: "Correction posée, sous surveillance.",
    maintenance: "Maintenance en cours.",
    other: "En cours.",
  },
  since: (when: string) => `Incident ouvert ${when}.`,
  uncertain: (vendor: string) => `${vendor} ne précise pas quels services sont touchés.`,
  said: (vendor: string, when: string | undefined) =>
    `Message ${of(vendor)}${when ? `, ${when}` : ""}`,
  noDetail: (vendor: string) => `${vendor} n’a pas encore publié d’explication.`,
  elsewhere: (count: number, vendor: string) =>
    `${plural(count, "autre incident", "autres incidents")} chez ${vendor}, sans lien annoncé avec cet outil`,

  banner: (vendor: string, tool: string, state: string) =>
    `${vendor} annonce un incident sur ${tool} : ${state.charAt(0).toLowerCase()}${state.slice(1)}`,
  bannerBody: "Votre serveur n’y est pour rien.",
  details: "Voir l’incident",
};
