import type { Schemas } from "@/lib/api";

type Service = Schemas["VoiceService"];

export const voice = {
  title: "Dictée",
  dictate: "Dicter",
  cancel: "Abandonner la dictée",
  finish: "Terminer la dictée",
  asking: "Ouverture du micro",
  recording: "Enregistrement",
  silent: "Le micro n’entend rien",
  writing: "Transcription en cours",
  retry: "Réessayer",
  dismiss: "Fermer",

  services: {
    openai: "OpenAI",
    groq: "Groq",
    wispr: "Wispr Flow",
    own: "Mon serveur",
  } satisfies Record<Service, string>,
  service: "Service de transcription",
  none: "Aucun service choisi. Le bouton micro du chat vous le demandera.",
  choose: "Choisir un service",
  change: "Modifier",
  summary: (service: string, language: string | undefined) =>
    language ? `${service}, ${language.toLowerCase()}` : `${service}, langue reconnue seule`,

  remote:
    "Votre voix part de votre serveur vers ce service, qui la transcrit et facture l’usage à votre compte. Relay ne garde pas l’enregistrement.",
  local:
    "Votre voix ne va qu’à cette adresse. Convient à whisper.cpp, faster-whisper, LocalAI et à tout service compatible avec l’API d’OpenAI.",
  key: "Clé d’API",
  keyKept: "Déjà enregistrée",
  keyHint: "Elle reste sur votre serveur et ne se relit pas.",
  keyHintWispr:
    "Wispr Flow accorde ses clés d’API sur demande. L’abonnement à son app n’en donne pas.",
  keyOptional: "Clé (facultative)",
  getKey: (service: string) => `Créer une clé chez ${service}`,
  url: "Adresse",
  urlHint:
    "Vue depuis votre serveur. S’il fait lui-même la transcription : http://127.0.0.1:8080. Si c’est votre Mac : son adresse Tailscale.",
  model: "Modèle (facultatif)",
  modelHint: "À remplir si votre serveur en propose plusieurs.",
  language: "Langue parlée",
  anyLanguage: "Reconnue seule",
  save: "Essayer et enregistrer",
  saving: "Essai en cours",
  forget: "Oublier ce service",
};
