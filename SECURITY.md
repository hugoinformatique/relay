# Sécurité

[English](#security)

Un jeton Relay donne un terminal sur votre serveur, avec vos droits. Merci de signaler une faille en privé,
pas dans un ticket public : onglet **Security** du dépôt, puis **Report a vulnerability**.

Indiquez la version de Relay, ce qu'un attaquant obtient et comment le reproduire. N'envoyez ni jeton, ni
mot de passe, ni adresse de serveur.

Seule la dernière version publiée reçoit des corrections.

Sont particulièrement concernés : l'écoute réseau de l'agent, l'authentification et l'appairage, la
vérification de l'identité du serveur, le Trousseau, les mises à jour, l'installation des skills et des
outils, et le script de protection du serveur, qui s'exécute en administrateur.
Un programme malveillant déjà lancé sous votre compte peut lire vos terminaux, avec ou sans Relay : voir
[les limites sans root](ROOT-LIMITS.md).

---

# Security

A Relay token gives a terminal on your server, with your permissions. Please report a vulnerability in
private, not in a public issue: **Security** tab of the repository, then **Report a vulnerability**.

Give the Relay version, what an attacker gains and how to reproduce it. Do not send any token, password or
server address.

Only the latest published version receives fixes.

Especially in scope: the agent's network listener, authentication and pairing, server identity checks, the
Keychain, updates, the installation of skills and tools, and the server protection script, which runs as an
administrator. A malicious program already running under your
account can read your terminals, with or without Relay: see
[limits without root](ROOT-LIMITS.md#limits-without-root).
