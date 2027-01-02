import { on } from "../platform";
import { away, Here, here, vault } from "./computer";

/** Textes français. Règles : vouvoiement, verbe et objet sur les boutons, pas de point dans les titres. */

import { assistants } from "./assistants";
import { chat } from "./chat";
import { config } from "./config";
import { effort, effortFailures } from "./effort";
import { format } from "./format";
import { library } from "./library";
import { news } from "./news";
import { panel } from "./panel";
import { plural } from "./plural";
import { prompts } from "./prompts";
import { routines } from "./routines";
import { today } from "./today";
import { review } from "./review";
import { security } from "./security";
import { pulls } from "./pulls";
import { services } from "./services";
import { shell } from "./shell";
import { usage } from "./usage";
import { voice } from "./voice";
import { weight, weightFailures } from "./weight";
import { issueFailures, issues } from "./issues";
import { pointFailures, points } from "./points";
import { search, searchFailures } from "./search";

const failures: Record<string, { what: string; fix: string }> = {
  unreachable: {
    what: "Le serveur ne répond pas",
    fix: "Vérifiez l’adresse, le port et votre connexion Internet, puis réessayez.",
  },
  connection_refused: {
    what: "Le serveur refuse la connexion",
    fix: "Aucun service SSH n’écoute sur ce port. Vérifiez le port, et que le SSH est activé sur cette machine.",
  },
  unknown_host: {
    what: "Cette adresse est introuvable",
    fix: "Vérifiez l’adresse, ou utilisez l’adresse IP de la machine.",
  },
  ssh_failed: {
    what: "La connexion SSH a échoué",
    fix: "Vérifiez que l’adresse et le port sont bien ceux d’un serveur SSH.",
  },
  ssh_interrupted: {
    what: "La connexion SSH s’est coupée",
    fix: "Vérifiez votre connexion Internet, puis réessayez.",
  },
  host_key_changed: {
    what: "L’identité du serveur a changé",
    fix: "S’il vient d’être réinstallé, retirez-le de Merja puis ajoutez-le de nouveau. Sinon, ne continuez pas : quelqu’un pourrait se faire passer pour lui.",
  },
  password_refused: {
    what: "Identifiant ou mot de passe refusé",
    fix: "Vérifiez l’utilisateur et le mot de passe, puis réessayez.",
  },
  password_disabled: {
    what: "Ce serveur n’accepte pas les mots de passe",
    fix: "Connectez-vous avec une clé SSH.",
  },
  second_factor: {
    what: "Ce serveur demande un second code",
    fix: "Merja ne le gère pas encore. Connectez-vous avec une clé SSH.",
  },
  key_refused: {
    what: "Le serveur refuse cette clé SSH",
    fix: "Choisissez une autre clé, ou connectez-vous avec un mot de passe si le serveur l’accepte.",
  },
  key_unreadable: {
    what: "Ce fichier n’est pas une clé SSH privée lisible",
    fix: "Choisissez le fichier sans extension « .pub », par exemple « id_ed25519 ».",
  },
  key_passphrase_needed: {
    what: "Cette clé est protégée",
    fix: "Saisissez sa phrase secrète.",
  },
  key_passphrase_wrong: {
    what: "Phrase secrète refusée",
    fix: "Vérifiez la phrase secrète de la clé, puis réessayez.",
  },
  dedicated_key_refused: {
    what: "Le serveur n’accepte pas la connexion par clé",
    fix: "Merja en a besoin pour ne pas garder votre mot de passe. Activez « PubkeyAuthentication » sur le serveur, puis réessayez.",
  },
  auth_timeout: {
    what: "Le serveur attend une validation",
    fix: "Avec Tailscale SSH, ouvrez le lien affiché dans le détail technique, puis réessayez.",
  },
  no_shell: {
    what: "Ce compte ne peut pas exécuter de commandes",
    fix: "Utilisez un compte doté d’un terminal, celui avec lequel vous administrez vos projets.",
  },
  unsupported_system: {
    what: "Ce serveur n’est pas compatible",
    fix: "Merja fonctionne sur Linux, avec un processeur x86-64 ou ARM 64 bits.",
  },
  agent_not_bundled: {
    what: "L’agent manque dans cette version de Merja",
    fix: "Réinstallez l’app, puis reprenez la configuration.",
  },
  send_failed: {
    what: "L’envoi de l’agent a échoué",
    fix: "Vérifiez l’espace disque du serveur et votre connexion, puis réessayez.",
  },
  send_damaged: {
    what: "Le fichier reçu par le serveur est incomplet",
    fix: "Relancez l’installation. Rien n’a été démarré.",
  },
  install_failed: {
    what: "L’agent n’a pas pu démarrer",
    fix: "Consultez le détail technique, corrigez la cause, puis relancez l’installation.",
  },
  tunnel_forbidden: {
    what: "Le serveur interdit les tunnels SSH",
    fix: "Autorisez « AllowTcpForwarding » dans sa configuration SSH, ou passez par Tailscale.",
  },
  agent_unreachable: {
    what: "L’agent ne répond pas",
    fix: "Merja réessaie. Si cela dure, vérifiez que le serveur est allumé.",
  },
  app_unreachable: {
    what: "Cette app ne répond plus",
    fix: "Relancez-la sur le serveur, puis réessayez.",
  },
  local_port_unavailable: {
    what: `Aucun port libre sur ${here}`,
    fix: `Fermez une app de développement ouverte sur ${here}, puis réessayez.`,
  },
  agent_missing: {
    what: "L’agent n’est pas installé sur ce serveur",
    fix: "Reprenez la configuration du serveur.",
  },
  known_host_changed: {
    what: `${Here} connaît un autre serveur à cette adresse`,
    fix: "Son identité diffère de celle enregistrée dans ~/.ssh/known_hosts. S’il vient d’être réinstallé, retirez cette adresse du fichier avec « ssh-keygen -R », puis réessayez. Sinon, ne continuez pas.",
  },
  response_too_large: {
    what: "Le serveur a renvoyé une réponse anormalement longue",
    fix: "Merja l’a refusée. Si cela se répète, vérifiez ce serveur.",
  },
  certificate_changed: {
    what: "L’identité de l’agent a changé",
    fix: "S’il vient d’être réinstallé, retirez le serveur dans les réglages, puis ajoutez-le de nouveau. Sinon, ne continuez pas.",
  },
  unauthorized: {
    what: "Cet appareil n’est plus autorisé",
    fix: "Reprenez la configuration du serveur pour l’autoriser de nouveau.",
  },
  token_missing: {
    what: `L’accès au serveur manque dans ${vault}`,
    fix: "Reprenez la configuration du serveur.",
  },
  phone_needs_tailscale: {
    what: "L’iPhone ne peut pas joindre ce serveur",
    fix: "Installez et connectez Tailscale sur le serveur et sur l’iPhone, avec le même compte, puis réessayez.",
  },
  secrets_failed: {
    what: on(
      "Le Trousseau de votre Mac refuse l’accès",
      "Le Gestionnaire d’identification de Windows refuse l’accès",
    ),
    fix: on(
      "Déverrouillez-le, autorisez Merja, puis réessayez.",
      "Fermez votre session Windows, rouvrez-la, puis réessayez.",
    ),
  },
  secrets_damaged: {
    what: `L’accès enregistré dans ${vault} est illisible`,
    fix: "Retirez ce serveur de Merja, puis ajoutez-le de nouveau.",
  },
  offline: {
    what: "Le serveur est hors ligne",
    fix: "L’action sera possible dès le retour de la connexion.",
  },
  command_timeout: {
    what: "Le serveur met trop de temps à répondre",
    fix: "Réessayez dans un instant.",
  },
  verify_timeout: {
    what: "Le terminal d’essai n’a pas répondu à temps",
    fix: "Le serveur est peut-être très chargé. Relancez la vérification.",
  },
  verify_not_resumed: {
    what: "Le terminal d’essai n’a pas repris au bon endroit",
    fix: "Relancez la vérification. Si l’échec se répète, réinstallez l’agent.",
  },
  verify_mismatch: {
    what: "Des lignes manquent après la reprise",
    fix: "Relancez la vérification. Si l’échec se répète, réinstallez l’agent.",
  },
  verify_cut: {
    what: "Le terminal d’essai s’est fermé trop tôt",
    fix: "Relancez la vérification.",
  },
  uninstall_failed: {
    what: "L’agent n’a pas pu être retiré",
    fix: "Consultez le détail technique, puis réessayez.",
  },
  tmux_missing: {
    what: "Le moteur de terminaux est introuvable",
    fix: "Réinstallez l’agent depuis les réglages.",
  },
  curl_missing: {
    what: "curl n’est pas installé sur le serveur",
    fix: "Il sert à télécharger vos outils IA. Demandez à l’administrateur du serveur de l’installer.",
  },
  tool_not_installed: {
    what: "Cet outil n’est pas installé sur le serveur",
    fix: "Installez-le depuis les outils IA.",
  },
  tool_updating: {
    what: "Cet outil est en cours de mise à jour",
    fix: "Réessayez dans un instant.",
  },
  account_not_found: {
    what: "Ce compte a été retiré de Merja",
    fix: "Ajoutez-le de nouveau, ou fermez la session qui s’en sert.",
  },
  update_elsewhere: {
    what: "Cette copie n’a pas été installée par Merja",
    fix: "Mettez-la à jour avec la commande qui a servi à l’installer.",
  },
  unknown_assistant: {
    what: "Cet outil n’est plus proposé par Merja",
    fix: "Il reste utilisable dans un terminal du serveur.",
  },
  mcp_not_found: {
    what: "Ce serveur MCP n’est plus dans vos réglages",
    fix: "Vérifiez de nouveau les connexions pour relire la liste.",
  },
  security_unavailable: {
    what: "Merja ne peut pas poser ces réglages ici",
    fix: "Ils demandent Debian ou Ubuntu, et un compte administrateur.",
  },
  session_not_found: {
    what: "Cette session n’existe plus",
    fix: "Elle a été terminée, peut-être depuis un autre appareil.",
  },
  recap_unavailable: {
    what: "Cette session ne peut pas préparer de reprise",
    fix: "Ouvrez une conversation avec un outil d’IA.",
  },
  recap_empty: {
    what: "Il n’y a encore rien à reprendre",
    fix: "Écrivez une première demande, puis réessayez.",
  },
  topic_not_found: {
    what: "Cette proposition n’est plus là",
    fix: "Elle a déjà été réglée, ici ou sur un autre appareil.",
  },
  session_starting: {
    what: "La session n’est pas encore prête",
    fix: "Attendez un instant, ou regardez le terminal : l’outil y pose peut-être une question.",
  },
  request_closed: {
    what: "Cette demande a déjà reçu une réponse",
    fix: "Elle a été réglée dans le terminal ou depuis un autre appareil.",
  },
  request_pending: {
    what: "Une question attend votre réponse",
    fix: "Répondez-y avant d’envoyer un nouveau message.",
  },
  terminal_only: {
    what: "Cette demande se règle dans le terminal",
    fix: "Ouvrez le terminal de la session.",
  },
  conversation_ambiguous: {
    what: "Plusieurs conversations peuvent être celle de ce terminal",
    fix: "Merja ne devine pas. Continuez dans le terminal.",
  },
  message_left: {
    what: "Une demande est apparue pendant la saisie",
    fix: "Votre message est resté dans le terminal, sans être envoyé. Ouvrez le terminal pour l’envoyer ou l’effacer.",
  },
  route_not_found: {
    what: "L’agent de ce serveur ne sait pas encore faire cela",
    fix: "Mettez-le à jour dans les réglages, puis réessayez.",
  },
  invalid_image: {
    what: "Cette image ne peut pas être jointe",
    fix: "Merja accepte les images PNG, JPEG, GIF et WebP.",
  },
  too_many_images: {
    what: "Dix images au plus par message",
    fix: "Envoyez les suivantes dans un autre message.",
  },
  not_a_git_repository: {
    what: "Ce projet n’est pas suivi par Git",
    fix: "Une copie de travail a besoin d’un dépôt Git avec au moins un commit.",
  },
  no_commit: {
    what: "Ce projet n’a encore aucun commit",
    fix: "Enregistrez un premier commit, ou travaillez sur place.",
  },
  invalid_copy_name: {
    what: "Ce nom ne convient pas à une copie",
    fix: "Il faut au moins une lettre ou un chiffre.",
  },
  branch_in_use: {
    what: "Cette branche est déjà ouverte dans un autre dossier",
    fix: "Choisissez un autre nom pour la copie.",
  },
  copy_failed: {
    what: "Git a refusé l’opération",
    fix: "Le détail ci-dessous vient de Git.",
  },
  copy_not_found: {
    what: "Cette copie n’existe plus",
    fix: "La liste se met à jour dans un instant.",
  },
  copy_in_use: {
    what: "Une session est ouverte dans cette copie",
    fix: "Terminez-la, puis réessayez.",
  },
  copy_has_changes: {
    what: "Cette copie contient du travail non enregistré",
    fix: "Enregistrez-le dans un commit ou annulez-le, puis réessayez.",
  },
  copy_has_commits: {
    what: "Cette copie contient des commits qui ne sont sur aucune branche",
    fix: "Créez une branche à cet endroit, puis réessayez.",
  },
  copy_has_processes: {
    what: "Des programmes tournent encore dans cette copie",
    fix: "Arrêtez-les, puis réessayez.",
  },
  branch_exists: {
    what: "Une branche porte déjà ce nom",
    fix: "Choisissez un autre nom pour la copie.",
  },
  folder_exists: {
    what: "Un dossier porte déjà ce nom",
    fix: "Choisissez un autre nom pour la copie.",
  },
  base_not_found: {
    what: "La branche de départ est introuvable",
    fix: "Vérifiez son nom ou choisissez-en une autre.",
  },
  invalid_base: {
    what: "Ce nom de branche de départ ne convient pas",
    fix: "Indiquez une branche, par exemple main ou origin/main.",
  },
  fetch_failed: {
    what: "Le dépôt distant n’a pas pu être lu",
    fix: "Rien n’a été créé. Vérifiez la connexion et vos identifiants Git sur le serveur.",
  },
  invalid_color: {
    what: "Cette couleur ne convient pas",
    fix: "Elle s’écrit #rrggbb.",
  },
  invalid_label: {
    what: "Ce nom ou cette note est trop long",
    fix: "80 caractères au plus pour le nom, 2 000 pour la note.",
  },
  labels_unreadable: {
    what: "Les noms et les couleurs ne peuvent pas être enregistrés",
    fix: "Le fichier projects.json du serveur est illisible. Réparez-le, puis réessayez.",
  },
  changes_moved: {
    what: "Les fichiers ont changé depuis votre lecture",
    fix: "Rien n’a été enregistré. Relisez-les, puis réessayez.",
  },
  commit_refused: {
    what: "Le commit est refusé",
    fix: "Rien n’a été enregistré. Voici ce que répond Git :",
  },
  commit_too_slow: {
    what: "Le commit prend trop de temps",
    fix: "Les contrôles du projet n’ont pas fini en cinq minutes. Rien n’a été enregistré.",
  },
  git_identity_missing: {
    what: "Git ne sait pas à quel nom enregistrer",
    fix: "Dans un terminal du serveur, lancez « git config --global user.name » suivi de votre nom, puis « git config --global user.email » suivi de votre adresse.",
  },
  invalid_message: {
    what: "Le message du commit ne convient pas",
    fix: "Écrivez une phrase sur ce que ces modifications changent.",
  },
  merge_in_progress: {
    what: "Une fusion est à terminer",
    fix: "Terminez-la dans le terminal, ou demandez-le à l’agent.",
  },
  no_files: {
    what: "Aucun fichier choisi",
    fix: "Cochez au moins un fichier à enregistrer.",
  },
  team_unavailable: {
    what: "Cet outil ne peut pas diriger une équipe",
    fix: "Choisissez Claude Code ou Codex.",
  },
  queue_full: {
    what: "Trop de demandes à la suite",
    fix: "Retirez-en, ou attendez que les premières soient parties.",
  },
  queue_sending: {
    what: "Cette demande est en train de partir",
    fix: "Elle apparaît dans la conversation dans un instant.",
  },
  queued_message_not_found: {
    what: "Cette demande est déjà partie",
    fix: "Regardez la conversation : elle y apparaît.",
  },
  image_not_found: {
    what: "Une image jointe n’est plus sur le serveur",
    fix: "Retirez-la, puis joignez-la de nouveau.",
  },
  mic_denied: {
    what: "Merja n’a pas accès au micro",
    fix: on(
      "Autorisez-le dans Réglages Système, Confidentialité et sécurité, Micro, puis réessayez.",
      "Autorisez-le dans Paramètres, Confidentialité et sécurité, Microphone, puis réessayez.",
    ),
  },
  mic_missing: {
    what: `Aucun micro sur ${here}`,
    fix: "Branchez un micro ou un casque, puis réessayez.",
  },
  mic_failed: {
    what: "Le micro ne s’ouvre pas",
    fix: "Fermez les autres apps qui l’utilisent, puis réessayez.",
  },
  nothing_heard: {
    what: "Rien n’a été entendu",
    fix: on(
      "Vérifiez le micro choisi dans Réglages Système, Son, puis parlez plus près.",
      "Vérifiez le micro choisi dans Paramètres, Système, Son, puis parlez plus près.",
    ),
  },
  voice_not_set: {
    what: "Aucun service de dictée n’est choisi",
    fix: "Choisissez-en un dans les réglages, section Dictée.",
  },
  voice_bad_url: {
    what: "Cette adresse n’est pas utilisable",
    fix: "Indiquez une adresse complète, par exemple http://127.0.0.1:8080.",
  },
  voice_not_encrypted: {
    what: "Cette adresse n’est pas chiffrée",
    fix: "Sans https, Merja n’accepte que votre serveur, son réseau local et Tailscale.",
  },
  voice_key_missing: {
    what: "Ce service demande une clé",
    fix: "Créez-la sur le site du service, puis collez-la ici.",
  },
  voice_key_refused: {
    what: "Le service refuse cette clé",
    fix: "Vérifiez qu’elle est entière, active et créée pour l’API.",
  },
  voice_not_found: {
    what: "Aucune transcription à cette adresse",
    fix: "Vérifiez le port, et le nom du modèle s’il est rempli.",
  },
  voice_too_long: {
    what: "Cet enregistrement est trop long",
    fix: "Dictez en plusieurs fois, cinq minutes au plus.",
  },
  voice_limited: {
    what: "Le service refuse d’en faire plus pour l’instant",
    fix: "Vérifiez le crédit de votre compte chez lui, ou attendez un peu.",
  },
  voice_failed: {
    what: "Le service de dictée a échoué",
    fix: "Réessayez. Si cela continue, consultez la page d’état du service.",
  },
  voice_unreachable: {
    what: "Le service de dictée ne répond pas",
    fix: "Merja l’appelle depuis votre serveur : vérifiez que le service tourne et que le serveur peut le joindre.",
  },
  voice_too_slow: {
    what: "La transcription prend trop de temps",
    fix: "Dictez moins long, ou choisissez un modèle plus léger sur votre serveur de transcription.",
  },
  voice_unreadable: {
    what: "Le service a répondu autre chose qu’un texte",
    fix: "Vérifiez que l’adresse mène à un service de transcription.",
  },
  invalid_audio: {
    what: "Cet enregistrement est illisible",
    fix: "Dictez de nouveau.",
  },
  chat_unavailable: {
    what: "Le chat n’est pas disponible pour cette session",
    fix: "Continuez dans le terminal : la session y est intacte.",
  },
  tool_closed: {
    what: "L’outil est fermé dans cette session",
    fix: "Rouvrez-la pour continuer la conversation.",
  },
  session_running: {
    what: "Un programme tourne encore dans ce terminal",
    fix: "Quittez-le, puis rouvrez la session.",
  },
  session_busy: {
    what: "La session travaille encore",
    fix: "Attendez qu’elle ait fini, ou répondez à sa question, puis réessayez.",
  },
  same_account: {
    what: "La session utilise déjà ce compte",
    fix: "Choisissez un autre compte.",
  },
  account_logged_out: {
    what: "Ce compte est déconnecté",
    fix: "Reconnectez-le depuis Réglages, dans Outils IA, puis réessayez.",
  },
  conversation_diverged: {
    what: "La conversation a continué séparément sous l’autre compte",
    fix: "Merja ne l’écrase pas. La session garde son compte actuel.",
  },
  wrong_account: {
    what: "Ce compte ne convient pas à cette session",
    fix: "Choisissez un compte du même outil.",
  },
  session_interrupted: {
    what: "Cette session est interrompue",
    fix: "Rouvrez-la pour continuer.",
  },
  invalid_source: {
    what: "Cette adresse ne désigne pas un dépôt GitHub",
    fix: "Collez l’adresse de sa page, par exemple https://github.com/anthropics/skills.",
  },
  bank_not_found: {
    what: "Ce dépôt est introuvable",
    fix: "Vérifiez l’adresse. Un dépôt privé ne peut pas être lu.",
  },
  bank_unreachable: {
    what: "GitHub ne répond pas",
    fix: "Votre serveur n’a pas pu le joindre. Réessayez dans un moment.",
  },
  bank_slow: {
    what: "Le téléchargement prend plus de temps que prévu",
    fix: "Il continue sur votre serveur. Réessayez dans un moment.",
  },
  bank_empty: {
    what: "Ce dépôt ne contient aucune skill",
    fix: "Une skill est un dossier avec un fichier SKILL.md. Essayez un autre dépôt.",
  },
  bank_too_big: {
    what: "Ce dépôt est trop gros",
    fix: "Merja s’arrête à 300 Mo, pour ne pas remplir votre serveur.",
  },
  git_missing: {
    what: "Git manque sur votre serveur",
    fix: "Merja s’en sert pour lire les banques de skills. Installez-le depuis Réglages, dans Outils IA.",
  },
  preview_expired: {
    what: "Cette skill vient de changer",
    fix: "Fermez cette fenêtre et ouvrez-la de nouveau pour voir la version actuelle.",
  },
  invalid_skill: {
    what: "Cette skill est mal formée",
    fix: "Son auteur doit la corriger. Rien n’a été installé.",
  },
  unsafe_skill: {
    what: "Merja refuse cette skill",
    fix: "Elle contient des liens ou des fichiers qui pourraient agir hors de son dossier. Rien n’a été installé.",
  },
  skill_too_big: {
    what: "Cette skill est trop grosse",
    fix: "Merja s’arrête à 500 fichiers et 25 Mo. Rien n’a été installé.",
  },
  skill_exists: {
    what: "Une autre skill porte déjà ce nom",
    fix: "Merja ne l’a pas touchée. Renommez ou retirez la vôtre sur le serveur, puis réessayez.",
  },
  skill_modified: {
    what: "Cette skill a été modifiée sur le serveur",
    fix: "Merja n’y a pas touché. Fermez cette fenêtre et rouvrez-la pour décider.",
  },
  no_tool: {
    what: "Aucun outil choisi",
    fix: "Choisissez Claude Code ou Codex, puis réessayez.",
  },
  outside_home: {
    what: "Le dossier des skills mène hors de votre dossier personnel",
    fix: "Merja n’écrit que chez vous. Vérifiez ce lien sur le serveur.",
  },
  finding_not_found: {
    what: "Ce réglage a changé entre-temps",
    fix: "La liste vient d’être relue. Rien n’a été modifié.",
  },
  finding_not_fixable: {
    what: "Ce réglage se retire à la main",
    fix: "Ouvrez un terminal et modifiez le fichier indiqué.",
  },
  folder_not_found: {
    what: "Ce dossier n’existe pas sur le serveur",
    fix: "Vérifiez le chemin, puis réessayez.",
  },
  invalid_root: {
    what: "Ce dossier ne peut pas contenir vos projets",
    fix: "Choisissez un dossier situé dans votre dossier personnel, par exemple ~/projets.",
  },
  invalid_clone_url: {
    what: "Cette adresse de dépôt n’est pas reconnue",
    fix: "Utilisez une adresse comme https://github.com/nom/projet ou git@github.com:nom/projet.git.",
  },
  invalid_project_name: {
    what: "Ce nom de dossier n’est pas possible",
    fix: "Utilisez des lettres, des chiffres, des points et des tirets.",
  },
  project_exists: {
    what: "Un dossier porte déjà ce nom",
    fix: "Choisissez un autre nom.",
  },
  account_exists: {
    what: "Ce compte est déjà ajouté",
    fix: "Choisissez un autre dossier de configuration.",
  },
  github_tool_missing: {
    what: "L’outil de GitHub n’est pas installé",
    fix: "Installez gh depuis l’écran des pull requests, puis réessayez.",
  },
  github_signed_out: {
    what: "GitHub demande une nouvelle connexion",
    fix: "Reconnectez-vous depuis l’écran des pull requests.",
  },
  github_unreachable: {
    what: "GitHub ne répond pas",
    fix: "Regardez l’état des services, puis réessayez dans un instant.",
  },
  github_rate_limited: {
    what: "GitHub demande de patienter",
    fix: "Trop de demandes ont été faites avec ce compte. Réessayez dans quelques minutes.",
  },
  github_refused: {
    what: "GitHub a refusé",
    fix: "Sa raison est dans le détail technique. Rien n’a été changé.",
  },
  pull_changed: {
    what: "La pull request a changé entre-temps",
    fix: "De nouveaux commits sont arrivés. Relisez-la avant de continuer.",
  },
  pull_not_found: {
    what: "Cette pull request est introuvable",
    fix: "Elle a été retirée, ou votre compte GitHub n’y a pas accès.",
  },
  not_on_github: {
    what: "Ce projet n’est pas relié à GitHub",
    fix: "Son dépôt distant doit être sur github.com.",
  },
  review_empty: {
    what: "Votre avis est vide",
    fix: "Écrivez quelques mots pour expliquer ce que vous attendez.",
  },
  review_too_long: {
    what: "Ce message est trop long pour GitHub",
    fix: "Raccourcissez-le, puis réessayez.",
  },
  update_running: {
    what: "Une mise à jour est déjà en cours",
    fix: "Attendez qu’elle se termine.",
  },
  update_timeout: {
    what: "L’agent n’a pas confirmé sa mise à jour",
    fix: "Vos sessions continuent. Vérifiez l’état du serveur dans un instant.",
  },
  update_check_failed: {
    what: "Merja n’a pas pu chercher de mise à jour",
    fix: "GitHub ne répond pas, ou ne propose aucune version pour l’instant. La vôtre continue de fonctionner. Réessayez plus tard.",
  },
  update_failed: {
    what: "La mise à jour n’a pas pu être installée",
    fix: "Votre version actuelle reste en place. Réessayez plus tard.",
  },
  agent_version_differs: {
    what: "Une autre version de l’agent est installée sur ce serveur",
    fix: "Elle n’a pas été touchée. Confirmez le remplacement pour la changer.",
  },
  agent_newer: {
    what: "L’agent de ce serveur est plus récent que cette app",
    fix: `Mettez Merja à jour sur ${here}.`,
  },
  no_previous_version: {
    what: "Il n’y a pas de version précédente à laquelle revenir",
    fix: "La version en service reste en place.",
  },
  file_too_large: {
    what: "Ce fichier dépasse 100 Mo",
    fix: "Joignez un fichier plus petit.",
  },
  session_files_full: {
    what: "Cette session a atteint la limite de fichiers joints",
    fix: "Ouvrez une nouvelle session pour en envoyer d’autres.",
  },
  too_many_files: {
    what: "Trop de fichiers pour un message",
    fix: "Joignez-en dix au plus.",
  },
  file_not_found: {
    what: "Ce fichier n’est plus sur le serveur",
    fix: "Joignez-le de nouveau.",
  },
  upload_interrupted: {
    what: "Le fichier n’est pas arrivé en entier",
    fix: "Vérifiez la connexion, puis renvoyez-le.",
  },
  ...routines.failures,
  ...prompts.failures,
  ...effortFailures,
  ...today.failures,
  ...pointFailures,
  ...searchFailures,
  ...issueFailures,
  ...weightFailures,
};

export const fr = {
  format,
  routines,
  prompts,
  today,

  /** Explication d’un échec, d’après son code. */
  failure: (code: string) =>
    failures[code] ?? {
      what: "L’opération a échoué",
      fix: `Réessayez. Si cela se répète, notez le code « ${code} ».`,
    },

  common: {
    app: "Merja",
    cancel: "Annuler",
    close: "Fermer",
    retry: "Réessayer",
    copy: "Copier",
    copied: "Copié",
    copyCommand: "Copier la commande",
    technicalDetail: "Détail technique",
    continue: "Continuer",
    back: "Revenir",
    later: "Plus tard",
    loading: "Chargement",
    unavailable: "indisponible",
    /** Touches nommées sur un clavier de PC. Le Mac montre ses symboles. */
    keys: { shift: "Maj", enter: "Entrée", esc: "Échap" },
    megabytes: (bytes: number) => `${Math.round(bytes / 1_048_576)} Mo`,
  },

  setup: {
    title: "Configuration",
    thisMac: Here,
    yourServer: "Votre serveur",
    backTo: (server: string) => `Revenir à ${server}`,
    steps: {
      place: "Machine",
      server: "Connexion",
      network: "Réseau",
      agent: "Agent",
      secure: "Sécurité",
      tools: "Outils IA",
      verify: "Vérification",
    },
    stepOf: (step: number, total: number) => `Étape ${step} sur ${total}`,

    place: {
      title: "Où vivront vos projets ?",
      intro: `Vos agents y travailleront en continu, même quand ${here} est ${away}.`,
      vps: { title: "Sur un VPS", body: "Vous louez déjà un serveur chez un hébergeur" },
      own: { title: "Sur une machine à moi", body: "Un ordinateur chez vous ou au bureau" },
      unsure: { title: "Je ne sais pas", body: "On choisit ensemble un serveur adapté" },
    },

    machine: {
      title: "Préparons votre machine",
      system: "Quel système utilise-t-elle ?",
      linux: "Linux",
      mac: "macOS",
      where: "Où se trouve-t-elle ?",
      here: `Sur le même réseau que ${here}`,
      away: "Ailleurs",
      tailscale: "Tailscale est-il installé ?",
      tailscaleHint: "Il relie vos appareils par un réseau privé, où que vous soyez.",
      notYet: "Pas encore",
      onBoth: "Sur les deux machines",
      macLater: "Un Mac ne peut pas encore accueillir vos agents",
      macLaterBody:
        "Merja sait travailler sur une machine Linux. Un Mac mini demande une version de l’agent qui n’est pas encore prête. En attendant, un VPS ou un PC sous Linux convient.",
      onThisMac: `Sur ${here}, installez Tailscale et connectez-vous.`,
      download: "Télécharger Tailscale",
      onMachine: "Sur la machine, ouvrez un terminal. Pour Ubuntu ou Debian, collez :",
      installs: (tailscale: boolean) =>
        `${tailscale ? "Ces commandes installent l’accès à distance et Tailscale" : "Cette commande installe l’accès à distance"}. Le mot de passe de la machine sera demandé, sans s’afficher pendant la saisie.`,
      readLocal: "Relevez son adresse. Prenez la première affichée.",
      readTailscale: "Relevez son adresse Tailscale.",
      localOnly:
        "Sans Tailscale, Merja ne la joindra que depuis ce réseau. Vous pourrez l’ajouter plus tard.",
      next: "J’ai son adresse",
    },

    choose: {
      title: "Que voulez-vous en faire ?",
      describe: "Décrivez vos projets en quelques mots",
      example: "Deux sites pour mon atelier, avec une base de données et des réservations",
      projects: "Combien de projets avancent en même temps ?",
      count: { one: "Un seul", few: "Deux ou trois", many: "Quatre ou plus" },
      needs: "De quoi auront-ils besoin ?",
      need: {
        database: "Une base de données ou Docker",
        browser: "Des essais dans un vrai navigateur",
      },
      gpu: "Un VPS courant n’a pas de carte graphique",
      gpuBody:
        "Faire tourner un modèle d’IA sur place demande une machine spécialisée, bien plus chère. Claude Code et Codex n’en ont pas besoin.",
      advise: "Voir le conseil",

      size: (size: number) => `Prenez ${size} Go de mémoire`,
      because: (
        cores: number,
        plan: { projects: "one" | "few" | "many"; database: boolean; browser: boolean },
      ) => {
        const count = {
          one: "un projet",
          few: "deux ou trois projets",
          many: "quatre projets ou plus",
        };
        const extras = [plan.database && "une base de données", plan.browser && "un navigateur"];
        const list = extras.filter(Boolean).join(" et ");
        return `De quoi mener ${count[plan.projects]}${list ? ` avec ${list}` : ""}. Visez ${cores} cœurs.`;
      },
      memory: "Mémoire du serveur",
      gigabytes: (size: number) => `${size} Go`,
      how: "Comment ce conseil est calculé",
      howBody:
        "Claude Code demande au moins 4 Go et Codex en conseille 8. Au-delà, c’est une estimation de Merja : environ 2 Go par projet ouvert, plus la base de données et le navigateur, avec une marge.",
      reading: "Lecture des prix et des stocks",
      offers: "Offres qui conviennent",
      ranking: (count: number) =>
        `Merja compare ${count} hébergeurs, pas tous. Prix TTC, du moins cher au plus cher hors promotion. Les offres épuisées sont à la fin.`,
      unpaid: "Aucun de ces liens n’est rémunéré.",
      paid: "Certains liens nous rémunèrent. Ils sont signalés et ne changent pas l’ordre.",
      paidLink: "Lien rémunéré",
      specs: (
        offer: { vcpus: number; ram_gb: number; disk_gb: number; arm: boolean },
        advised: number,
      ) => [
        `${plural(offer.vcpus, "cœur", "cœurs")}${offer.arm ? " ARM" : ""}${offer.vcpus < advised ? ` (${advised} conseillés)` : ""}`,
        `${offer.ram_gb} Go de mémoire`,
        `${offer.disk_gb} Go de disque`,
      ],
      stock: {
        available: "En stock",
        sold_out: "Épuisé en Europe",
        unknown: "Stock à vérifier sur le site",
      },
      at: (regions: string[]) => ` : ${regions.join(", ")}`,
      /** Villes que le cœur nomme en français et qui s’écrivent autrement ailleurs. */
      cities: { Varsovie: "Varsovie", Limbourg: "Limbourg" } as Record<string, string>,
      monthly: (price: string) => `${price} par mois`,
      noPrice: "Prix sur le site",
      promotion: (price: string, then: string) => `${price} puis ${then} par mois`,
      commitment: (months: number) => `engagement de ${months} mois`,
      free: "sans engagement",
      setup: (price: string) => `${price} de mise en service`,
      setupUnknown: "mise en service à vérifier",
      readAt: (date: string) => `prix lu le ${date}`,
      more: (count: number) => `Voir ${plural(count, "autre offre", "autres offres")}`,
      fewer: "Voir moins d’offres",
      order: "Au moment de commander",
      orderBody:
        "Choisissez Ubuntu 24.04 ou Debian 13, sans option payante. Gardez l’adresse IP et le mot de passe que l’hébergeur vous enverra : ce sont les deux choses que Merja vous demandera.",
      bought: "J’ai mon serveur",
      change: "Modifier mes réponses",
    },

    server: {
      title: "Connectez votre serveur",
      intro: on(
        "Vos projets et vos agents y vivront. Vous pourrez fermer ce Mac sans rien arrêter.",
        "Vos projets et vos agents y vivront. Vous pourrez éteindre ce PC sans rien arrêter.",
      ),
      host: "Adresse du serveur",
      hints: {
        vps: "L’adresse IP ou le nom donné par votre hébergeur",
        local: "L’adresse affichée par la commande, par exemple 192.168.1.20",
        tailscale: "L’adresse affichée par Tailscale. Elle commence par 100",
      },
      hostMissing: "Saisissez l’adresse, par exemple 203.0.113.10",
      user: "Utilisateur",
      userMissing: "Saisissez l’utilisateur, par exemple root ou ubuntu",
      port: "Port SSH",
      portInvalid: "Entre 1 et 65535",
      connect: "Continuer",
      change: "Modifier l’adresse",
    },

    login: {
      title: (host: string) => `Identifiez-vous sur ${host}`,
      fingerprint: "Empreinte du serveur",
      knownHost: `${Here} connaît déjà ce serveur.`,
      newHost:
        "Première connexion à ce serveur. Si votre hébergeur affiche une empreinte, comparez-la avant de continuer.",
      method: "Méthode d’identification",
      password: "Mot de passe",
      passwordMissing: "Saisissez le mot de passe",
      passwordHint: `Il sert une seule fois et n’est jamais enregistré. Merja crée ensuite sa propre clé SSH, gardée dans ${vault}.`,
      key: "Clé SSH",
      keyAutomatic: `Merja essaie les clés de ${here}, celles de l’agent SSH puis du dossier ${on("~/.ssh", ".ssh")}.`,
      keyFile: "Choisir un fichier de clé",
      keyFileTitle: "Choisir une clé SSH privée",
      keyAutomaticAgain: `Utiliser les clés de ${here}`,
      passphrase: "Phrase secrète de la clé",
      open: "Tailscale vous a déjà identifié. Aucun mot de passe n’est nécessaire.",
      whatChanges: "Ce que Merja ajoute sur le serveur",
      keyLine: "Une ligne à la fin de ~/.ssh/authorized_keys, retirée si vous désinstallez Merja :",
      submit: "Se connecter",
    },

    network: {
      checking: "Vérification du réseau",
      direct: "Connexion directe et privée",
      directBody: `Tailscale relie ${here} et votre serveur. Aucun port n’est ouvert sur Internet, et la reprise est immédiate quand vous changez de réseau.`,
      tunnel: "Merja passera par votre connexion SSH",
      tunnelBody:
        "Tout fonctionne ainsi. Avec Tailscale, un réseau privé gratuit pour un usage personnel, la reprise est plus rapide et vous pourrez vous passer du port SSH public.",
      thisMac: Here,
      server: "Votre serveur",
      connected: "connecté à Tailscale",
      stopped: "Tailscale installé, mais déconnecté",
      missing: "sans Tailscale",
      apart:
        "Les deux sont connectés, mais ne se joignent pas. Vérifiez qu’ils utilisent le même compte Tailscale.",
      installMac: "Télécharger Tailscale",
      openMac: `Ouvrez Tailscale sur ${here} et connectez-vous.`,
      serverCommands: "À exécuter sur le serveur, avec un compte administrateur",
      checkAgain: "Vérifier à nouveau",
      continueTunnel: "Continuer avec SSH",
    },

    agent: {
      title: "Installez l’agent Merja",
      intro:
        "Ce programme garde vos sessions ouvertes sur le serveur. Il s’installe dans votre dossier personnel, sans droits administrateur.",
      steps: {
        send: "Envoyer l’agent",
        install: "L’installer et le démarrer",
        clean: "Effacer le fichier d’envoi",
        check: "Établir la connexion chiffrée",
      },
      size: (size: string) => `${size}, vérifié à l’arrivée`,
      show: "Voir les commandes exactes",
      typed: "Commandes exécutées par Merja",
      then: "Ce que fait l’installateur",
      submit: "Installer l’agent",
      replaceTitle: "Une autre version de l’agent est déjà installée",
      replaceBody: (installed: string | null, proposed: string) =>
        `${installed ? `En place : version ${installed}.` : "Version en place inconnue."} Proposée par ${here} : version ${proposed}. Rien n’est remplacé sans votre accord, et vos sessions sont conservées.`,
      replace: (version: string) => `Remplacer par la version ${version}`,
      again: "Relancer l’installation",
      undone: "Le serveur a été remis dans son état d’origine.",
      done: "L’agent est installé",
      notes: {
        is_root: {
          title: "Vous utilisez le compte root",
          body: "Les agents IA auront tous les droits sur ce serveur, et certains refusent de travailler ainsi. Un compte ordinaire est préférable.",
        },
        no_systemd: {
          title: "L’agent ne se relancera pas seul après une panne",
          body: "Il manque systemd à ce serveur, le programme qui s’en charge d’habitude.",
        },
        git_missing: {
          title: "Git n’est pas installé",
          body: "Les branches et les modifications de vos projets ne s’afficheront pas.",
        },
        low_memory: {
          title: "Moins de 4 Go de mémoire",
          body: "Claude Code peut y manquer de place sur de gros projets.",
        },
        low_disk: {
          title: "Moins de 200 Mo libres sur le disque",
          body: "Libérez de la place avant d’installer l’agent.",
        },
        already_installed: {
          title: "Un agent est déjà présent",
          body: "Il sera mis à jour et vos sessions seront conservées.",
        },
        no_restart_after_reboot: {
          title: "L’agent ne repartira pas seul après un redémarrage",
          body: "Merja vous le signalera si le serveur redémarre.",
        },
        tmux_missing: {
          title: "Le moteur de terminaux est absent",
          body: "Les sessions ne pourront pas s’ouvrir.",
        },
      } as Record<string, { title: string; body: string }>,
    },

    secure: {
      title: "Protégez votre serveur",
      intro: "Quatre réglages contre les robots qui visitent chaque serveur.",
      later: "Plus tard",
    },

    tools: {
      title: "Préparez vos outils IA",
      intro: "Ils s’exécutent sur le serveur, avec vos propres abonnements.",
      skip: "Passer cette étape",
    },

    verify: {
      title: "Vérifiez que rien ne se perd",
      intro:
        "Merja ouvre un vrai terminal, le coupe pendant qu’il travaille, puis compare chaque ligne après la reprise.",
      steps: {
        open: "Ouvrir un terminal sur le serveur",
        write: "Lancer un programme qui écrit en continu",
        cut: "Couper la connexion pendant qu’il travaille",
        resume: "Reprendre sans ligne manquante",
      },
      submit: "Lancer la vérification",
      done: "Votre serveur est prêt",
      doneBody: `La session a continué sans ${here} et a repris à la ligne exacte.`,
      phone:
        "Vous avez l’app iPhone de Merja ? Ouvrez-la avec Tailscale connecté au même compte : elle propose ce serveur toute seule.",
      finish: "Ouvrir Merja",
    },
  },

  forget: {
    abandon: "Abandonner la configuration",
    abandonTitle: "Abandonner la configuration ?",
    remove: "Retirer ce serveur",
    removeTitle: (name: string) => `Retirer ${name} ?`,
    body: "Merja arrête son agent et les sessions ouvertes, puis efface du serveur l’agent et sa clé SSH. Vos projets, Claude Code et Codex restent en place.",
    confirm: "Tout retirer du serveur",
    onlyHere: `Oublier sur ${here} seulement`,
    onlyHereBody: `Le serveur ne répond pas ? Vous pouvez l’oublier sur ${here}. L’agent et la clé y resteront.`,
  },

  needs: {
    title: "Une commande reste à lancer sur le serveur",
    titleByHand: "Il manque un programme sur le serveur",
    why: {
      linger: "Sans elle, le serveur arrête vos sessions quand vous vous déconnectez.",
      git: "Git manque pour suivre vos projets.",
      curl: "curl manque pour installer Claude Code et Codex.",
    },
    ask: "Elle demande les droits administrateur, que votre compte ne semble pas avoir.",
    run: "Ouvrir un terminal",
    terminal: "Préparation du serveur",
    help: "Tapez votre mot de passe du serveur, puis Entrée. Rien ne s’affiche pendant la saisie et Merja ne l’enregistre pas.",
    done: "Le serveur est complet",
  },

  tools: {
    missing: "Non installé",
    version: (version: string) => `Version ${version}`,
    versionUnknown: "Installé, version inconnue",
    newer: (current: string, latest: string) => `${current}, ${latest} disponible`,
    install: (name: string) => `Installer ${name}`,
    update: "Mettre à jour",
    updateTitle: (name: string) => `Mettre à jour ${name}`,
    inUse: (names: string[]) =>
      names.length === 1
        ? `La session « ${names[0]} » s’en sert.`
        : `${names.length} sessions s’en servent : ${names.map((name) => `« ${name} »`).join(", ")}.`,
    reopens: (count: number) =>
      count > 1
        ? "Merja les rouvre ensuite au même point de la conversation. Une réponse en cours serait interrompue."
        : "Merja la rouvre ensuite au même point de la conversation. Une réponse en cours serait interrompue.",
    reopensTool: "Merja relance ensuite l’outil. Une réponse en cours serait interrompue.",
    closeAndUpdate: (count: number) =>
      count > 1 ? "Fermer les sessions et mettre à jour" : "Fermer la session et mettre à jour",
    auto: "Mettre à jour mes outils automatiquement",
    autoBody: `Le serveur s’en charge, même quand ${here} est ${away}. Il attend toujours qu’aucune session ne s’en serve.`,
    expires: (days: number) =>
      days === 0 ? "expire aujourd’hui" : `expire dans ${days === 1 ? "un jour" : `${days} jours`}`,
    running: "Commande en cours :",
    jobFailed: (name: string) => `L’opération sur ${name} a échoué`,
    jobFix: "Lisez les dernières lignes ci-dessous, corrigez la cause, puis réessayez.",
    connected: "connecté",
    login: { logged_in: "connecté", logged_out: "non connecté", unknown: "état inconnu" },
    signIn: "Se connecter",
    signInAgain: "Se connecter de nouveau",
    addAccount: "Ajouter un compte",
    addTitle: (name: string) => `Ajouter un compte ${name}`,
    accountName: "Nom du compte",
    accountExample: "Travail",
    accountHint: "Pour le reconnaître dans Merja. Chaque compte garde ses propres réglages.",
    accountMissing: "Donnez un nom, par exemple Travail",
    accountActions: (label: string) => `Actions du compte ${label}`,
    removeAccount: "Retirer le compte de Merja",
    rename: "Renommer",
    renameTitle: "Renommer le compte",
    found: (folder: string) => `trouvé dans ${folder}`,
    addFound: "Ajouter",
    adopt: (label: string) => `Ajouter le compte ${label}`,
    loginTitle: (label: string) => `Connexion du compte ${label}`,
    loginHelp: `Suivez les instructions du terminal. Les liens s’ouvrent sur ${here}.`,
    loginDone: "Compte connecté",
  },

  terminal: {
    reconnecting: "Reconnexion en cours. Votre session continue.",
    interrupted: "Session interrompue par un redémarrage du serveur",
    ended: "Session terminée",
    reopen: "Rouvrir la session",
    find: "Rechercher dans la session",
    findPrevious: "Résultat précédent",
    findNext: "Résultat suivant",
  },

  shell,
  chat,
  usage,
  config,
  effort,
  assistants,
  library,
  news,
  security,
  pulls,
  review,
  services,
  voice,
  weight,
  panel,
  points,
  search,
  issues,
};
