import Foundation

/// Ce qui n'a pas marché, avec les mots pour le dire. `code` est celui de l'agent, ou un code de l'app.
public struct Failure: Error, Hashable, Sendable {
  public var code: String
  /// Message technique, montré seulement sur demande.
  public var detail: String?

  public init(_ code: String, detail: String? = nil) {
    self.code = code
    self.detail = detail
  }

  public static let offline = Failure("offline")
  public static let cancelled = Failure("cancelled")

  /// Le serveur est injoignable : l'app réessaie d'elle-même.
  public var isOffline: Bool { code == "offline" }
  /// L'appareil a été révoqué, ou le certificat a changé : réessayer ne servirait à rien.
  public var isFinal: Bool { code == "unauthorized" || code == "certificate_changed" }

  public var what: String { Self.words[code]?.0 ?? "Le serveur a refusé cette action" }
  public var fix: String { Self.words[code]?.1 ?? "Réessayez. Si cela se répète, regardez depuis l’app Mac." }

  static let words: [String: (String, String)] = [
    "offline": ("Le serveur ne répond pas", "Vérifiez que Tailscale est connecté sur cet iPhone et que le serveur est allumé."),
    "timeout": ("Le serveur met trop de temps à répondre", "Réessayez dans un instant."),
    "invalid_response": ("La réponse du serveur est illisible", "Mettez à jour Relay sur l’iPhone et sur le serveur."),
    "certificate_changed": ("L’identité du serveur a changé", "S’il vient d’être réinstallé, retirez-le dans les réglages puis reliez-le de nouveau. Sinon, ne continuez pas."),
    "unauthorized": ("Cet iPhone n’est plus autorisé", "Reliez-le de nouveau : tapez relay-agent pair sur le serveur, ou passez par l’app Mac, dans Appareils autorisés."),
    "pairing_refused": ("Ce code n’est plus valable", "Il sert une seule fois et expire en cinq minutes. Demandez-en un nouveau."),
    "not_relay": ("Ce code ne vient pas de Relay", "Affichez-le avec relay-agent pair sur le serveur, ou depuis l’app Mac, dans Appareils autorisés."),
    "link_newer": ("Ce code demande une version plus récente", "Mettez à jour Relay sur cet iPhone, puis réessayez."),
    "link_damaged": ("Ce lien est incomplet", "Copiez-le de nouveau, en entier."),
    "vault_failed": ("Le Trousseau de l’iPhone refuse l’accès", "Déverrouillez l’iPhone, puis réessayez."),
    "route_not_found": ("L’agent de ce serveur ne sait pas encore faire cela", "Mettez-le à jour depuis l’app Mac, dans les réglages."),
    "mic_denied": ("Relay n’a pas accès au micro", "Autorisez-le dans les réglages d’iOS, à la page de Relay."),
    "mic_failed": ("Le micro ne s’ouvre pas", "Terminez l’appel ou fermez l’app qui l’utilise, puis réessayez."),
    "nothing_heard": ("Rien n’a été entendu", "Parlez plus près du micro, puis réessayez."),
    "speech_denied": ("Relay ne peut pas utiliser la reconnaissance vocale", "Autorisez-la dans les réglages d’iOS, à la page de Relay, ou choisissez un service de dictée."),
    "speech_unavailable": ("Cet iPhone ne sait pas transcrire seul", "Choisissez un service dans les réglages de Relay, à la ligne Dictée."),
    "speech_failed": ("L’iPhone n’a pas pu transcrire", "Réessayez, ou choisissez un service dans les réglages de Relay, à la ligne Dictée."),
    "voice_not_set": ("Aucun service de dictée n’est choisi", "Choisissez-en un dans les réglages, à la ligne Dictée."),
    "voice_bad_url": ("Cette adresse n’est pas utilisable", "Indiquez une adresse complète, par exemple http://127.0.0.1:8080."),
    "voice_not_encrypted": ("Cette adresse n’est pas chiffrée", "Sans https, Relay n’accepte que votre serveur, son réseau local et Tailscale."),
    "voice_key_missing": ("Ce service demande une clé", "Créez-la sur le site du service, puis collez-la ici."),
    "voice_key_refused": ("Le service refuse cette clé", "Vérifiez qu’elle est entière, active et créée pour l’API."),
    "voice_not_found": ("Aucune transcription à cette adresse", "Vérifiez le port, et le nom du modèle s’il est rempli."),
    "voice_too_long": ("Cet enregistrement est trop long", "Dictez en plusieurs fois, cinq minutes au plus."),
    "voice_limited": ("Le service refuse d’en faire plus pour l’instant", "Vérifiez le crédit de votre compte chez lui, ou attendez un peu."),
    "voice_failed": ("Le service de dictée a échoué", "Réessayez. Si cela continue, consultez la page d’état du service."),
    "voice_unreachable": ("Le service de dictée ne répond pas", "Relay l’appelle depuis votre serveur : vérifiez que le service tourne et que le serveur peut le joindre."),
    "voice_too_slow": ("La transcription prend trop de temps", "Dictez moins long, ou choisissez un modèle plus léger sur votre serveur de transcription."),
    "voice_unreadable": ("Le service a répondu autre chose qu’un texte", "Vérifiez que l’adresse mène à un service de transcription."),
    "invalid_audio": ("Cet enregistrement est illisible", "Dictez de nouveau."),
    "invalid_image": ("Cette image ne peut pas être jointe", "Relay accepte les images PNG, JPEG, GIF, HEIC et WebP."),
    "too_many_images": ("Dix images au plus par message", "Envoyez les suivantes dans un autre message."),
    "queue_full": ("Trop de demandes à la suite", "Retirez-en, ou attendez que les premières soient parties."),
    "queue_sending": ("Cette demande est en train de partir", "Elle apparaît dans la conversation dans un instant."),
    "queued_message_not_found": ("Cette demande est déjà partie", "Regardez la conversation : elle y apparaît."),
    "image_not_found": ("Une image jointe n’est plus sur le serveur", "Retirez-la, puis joignez-la de nouveau."),
    "not_a_git_repository": ("Ce projet n’est pas suivi par Git", "Une copie de travail a besoin d’un dépôt Git avec au moins un commit."),
    "no_commit": ("Ce projet n’a encore aucun commit", "Enregistrez un premier commit, ou travaillez sur place."),
    "invalid_copy_name": ("Ce nom ne convient pas à une copie", "Il faut au moins une lettre ou un chiffre."),
    "branch_in_use": ("Cette branche est déjà ouverte dans un autre dossier", "Choisissez un autre nom pour la copie."),
    "copy_failed": ("Git a refusé l’opération", "Le détail ci-dessous vient de Git."),
    "copy_not_found": ("Cette copie n’existe plus", "La liste se met à jour dans un instant."),
    "copy_in_use": ("Une session est ouverte dans cette copie", "Terminez-la, puis réessayez."),
    "copy_has_changes": ("Cette copie contient du travail non enregistré", "Enregistrez-le dans un commit ou annulez-le, puis réessayez."),
    "copy_has_commits": ("Cette copie contient des commits qui ne sont sur aucune branche", "Créez une branche à cet endroit, puis réessayez."),
    "changes_moved": ("Les fichiers ont changé depuis votre lecture", "Rien n’a été enregistré. Relisez-les, puis réessayez."),
    "commit_refused": ("Le commit est refusé", "Rien n’a été enregistré. Voici ce que répond Git :"),
    "commit_too_slow": ("Le commit prend trop de temps", "Les contrôles du projet n’ont pas fini en cinq minutes. Rien n’a été enregistré."),
    "git_identity_missing": ("Git ne sait pas à quel nom enregistrer", "Dans un terminal du serveur, lancez « git config --global user.name » suivi de votre nom, puis « git config --global user.email » suivi de votre adresse."),
    "invalid_message": ("Le message du commit ne convient pas", "Écrivez une phrase sur ce que ces modifications changent."),
    "merge_in_progress": ("Une fusion est à terminer", "Terminez-la dans le terminal, ou demandez-le à l’agent."),
    "no_files": ("Aucun fichier choisi", "Choisissez au moins un fichier à enregistrer."),
    "team_unavailable": ("Cet outil ne peut pas diriger une équipe", "Choisissez Claude Code ou Codex."),
    "app_not_found": ("Cette app ne tourne plus sur le serveur", "Demandez à l’agent de la relancer."),
    "app_unreachable": ("L’app ne répond pas", "Elle s’est peut-être arrêtée, ou elle redémarre. Réessayez, ou demandez à l’agent de la relancer."),
    "site_port_unavailable": ("L’iPhone n’a pas pu ouvrir de passage vers cette app", "Fermez cet écran, puis rouvrez-la."),
    "session_not_found": ("Cette session n’existe plus", "Elle a été terminée, peut-être depuis un autre appareil."),
    "session_starting": ("La session n’est pas encore prête", "Attendez un instant, ou regardez le terminal : l’outil y pose peut-être une question."),
    "session_running": ("Un programme tourne encore dans ce terminal", "Quittez-le, puis rouvrez la session."),
    "session_busy": ("La session travaille encore", "Attendez qu’elle ait fini, ou répondez à sa question, puis réessayez."),
    "session_interrupted": ("Cette session est interrompue", "Rouvrez-la pour continuer."),
    "request_closed": ("Cette demande a déjà reçu une réponse", "Elle a été réglée dans le terminal ou depuis un autre appareil."),
    "request_pending": ("Une question attend votre réponse", "Répondez-y avant d’envoyer un nouveau message."),
    "chat_unavailable": ("Le chat n’est pas disponible pour cette session", "Continuez dans le terminal : la session y est intacte."),
    "tool_closed": ("L’outil est fermé dans cette session", "Rouvrez-la pour continuer la conversation."),
    "tool_not_installed": ("Cet outil n’est pas installé sur le serveur", "Installez-le depuis l’app Mac, dans Outils IA."),
    "tool_updating": ("Cet outil est en cours de mise à jour", "Réessayez dans un instant."),
    "tmux_missing": ("Le moteur de terminaux est introuvable", "Réinstallez l’agent depuis l’app Mac."),
    "account_not_found": ("Ce compte a été retiré de Relay", "Choisissez un autre compte, ou ajoutez-le de nouveau depuis le Mac."),
    "account_logged_out": ("Ce compte est déconnecté", "Reconnectez-le depuis l’app Mac, dans Outils IA."),
    "same_account": ("La session utilise déjà ce compte", "Choisissez un autre compte."),
    "wrong_account": ("Ce compte ne convient pas à cette session", "Choisissez un compte du même outil."),
    "conversation_diverged": ("La conversation a continué séparément sous l’autre compte", "Relay ne l’écrase pas. La session garde son compte actuel."),
    "project_not_found": ("Ce projet est introuvable", "Son dossier a été déplacé ou supprimé sur le serveur."),
    "pull_changed": ("Cette pull request a changé entre-temps", "Relisez les nouveaux commits avant de décider."),
    "github_refused": ("GitHub a refusé cette action", "Regardez les règles du dépôt et vos droits, puis réessayez."),
    "github_tool_missing": ("L’outil de GitHub manque sur le serveur", "Installez-le depuis l’app Mac, dans Pull requests."),
    "not_on_github": ("Ce projet n’est pas relié à GitHub", "Son dépôt distant n’est pas sur github.com."),
    "pull_not_found": ("Cette pull request est introuvable", "Elle a été retirée, ou votre compte ne peut plus la lire."),
    "tool_refused": ("L’outil a refusé cette action", "Réessayez, ou regardez dans le terminal."),
    "sessions_open": ("Des sessions utilisent encore cet outil", "Terminez-les, puis relancez la mise à jour."),
    "already_running": ("Cette action est déjà en cours", "Attendez qu’elle se termine."),
    "chat_not_ready": ("La conversation n’est pas encore prête", "Réessayez dans un instant."),
    "too_slow": ("Le serveur met trop de temps à répondre", "Réessayez dans un instant."),
    "bad_push_key": ("Cette clé n’est pas une clé d’envoi Apple", "Choisissez le fichier AuthKey_….p8 téléchargé depuis votre compte développeur."),
    "push_not_registered": ("Cet iPhone n’est pas encore inscrit", "Autorisez les notifications, puis réessayez."),
    "seal_failed": ("Le contenu n’a pas pu être déchiffré", "Reliez de nouveau cet iPhone au serveur."),
  ]
}
