#!/bin/sh
# Ajoute au home jetable du VPS simulé une consommation, des MCP, des skills et des consignes, aux
# formats lus par l'agent. Tout est inventé. Lancé après demo.sh, avec HOME pointant sur ce dossier.
set -eu
case "$HOME" in /tmp/*|*/demo-home*) ;; *) echo "home inattendu : $HOME" >&2; exit 1 ;; esac
agent="$(cd "$(dirname "$0")/../../.." && pwd)/target/debug/relay-agent"
now=$(date +%s)

iso() { date -u -d "@$1" +%Y-%m-%dT%H:%M:%SZ; }

# --- Journaux de Claude Code : une réponse par ligne, sur trente jours avec des jours sans rien.
claude_dir="$HOME/.claude/projects/-home-demo-projets-atelier-velo"
mkdir -p "$claude_dir"
claude_log="$claude_dir/11111111-1111-4111-8111-111111111111.jsonl"
: > "$claude_log"
d=29
while [ "$d" -ge 0 ]; do
  case "$d" in 4|11|12|18|19|25|26) d=$((d - 1)); continue ;; esac
  k=$(( (d * 7919 + 13) % 10 + 2 ))
  # La plupart à l'atelier, un peu à la facturation et hors de tout projet.
  case $((d % 5)) in 1) cwd="$HOME/projets/facturation" ;; 3) cwd="$HOME" ;; *) cwd="$HOME/projets/atelier-velo" ;; esac
  # Une conversation reprise chaque jour : le premier message, après la nuit, est relu sans cache.
  i=0
  while [ "$i" -lt $((k * 2)) ]; do
    size=$((118000 + i * 4200))
    if [ "$i" -eq 0 ]; then read=0; write=$size; else read=$((size - 9000)); write=9000; fi
    printf '{"type":"assistant","timestamp":"%s","cwd":"%s","sessionId":"11111111-1111-4111-8111-111111111111","message":{"id":"msg_demo_%s_%s","role":"assistant","model":"claude-sonnet-5-6","usage":{"input_tokens":4,"cache_read_input_tokens":%s,"cache_creation_input_tokens":%s,"cache_creation":{"ephemeral_1h_input_tokens":%s,"ephemeral_5m_input_tokens":0},"output_tokens":3700}}}\n' \
      "$(iso $((now - d * 86400 - 6600 + i * 240)))" "$cwd" "$d" "$i" "$read" "$write" "$write" >> "$claude_log"
    i=$((i + 1))
  done
  d=$((d - 1))
done

# --- Sessions de Codex : cumuls de jetons et limites de l'abonnement.
d=27
while [ "$d" -ge 0 ]; do
  at=$((now - d * 86400 - 900))
  dir="$HOME/.codex/sessions/$(date -d "@$at" +%Y/%m/%d)"
  mkdir -p "$dir"
  id="22222222-2222-4222-8222-0000000000$(printf '%02d' "$d")"
  k=$(( (d * 31 + 5) % 7 + 1 ))
  case $((d % 9)) in 0) cwd="$HOME/projets/facturation" ;; 3) cwd="$HOME/projets/notes" ;; *) cwd="$HOME/projets/atelier-velo" ;; esac
  totals=$(printf '{"input_tokens":%s,"cached_input_tokens":%s,"output_tokens":%s}' $((k * 92000)) $((k * 61000)) $((k * 5200)))
  {
    printf '{"timestamp":"%s","type":"session_meta","payload":{"id":"%s","cwd":"%s"}}\n' "$(iso "$at")" "$id" "$cwd"
    printf '{"timestamp":"%s","type":"turn_context","payload":{"model":"gpt-6-codex"}}\n' "$(iso "$at")"
    printf '{"timestamp":"%s","type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":%s,"last_token_usage":%s},"rate_limits":{"limit_id":"codex","plan_type":"plus","primary":{"used_percent":96.4,"window_minutes":300,"resets_at":%s},"secondary":{"used_percent":34,"window_minutes":10080,"resets_at":%s}}}}\n' \
      "$(iso "$at")" "$totals" "$totals" $((now + 4200)) $((now + 3 * 86400))
  } > "$dir/rollout-demo-$id.jsonl"
  d=$((d - 3))
done

# --- Limites de Claude : elles arrivent par la ligne d'état, comme en vrai.
status() { # conversation, contexte, coût
  # Un compte peut avoir les siennes : pourcentage et secondes restantes, sur 5 heures puis 7 jours.
  limits="${CLAUDE_CONFIG_DIR:-$HOME/.claude}/demo-limits"
  if [ -e "$limits" ]; then read -r five five_left week week_left < "$limits" || true
  else five=42 five_left=8100 week=83 week_left=172800; fi
  printf '{"session_id":"%s","model":{"id":"claude-sonnet-5-6"},"context_window":{"used_percentage":%s},"cost":{"total_cost_usd":%s},"rate_limits":{"five_hour":{"used_percentage":%s,"resets_at":%s},"seven_day":{"used_percentage":%s,"resets_at":%s}}}' \
    "$1" "$2" "$3" "$five" $(($(date +%s) + five_left)) "$week" $(($(date +%s) + week_left))
}
if [ -x "$agent" ]; then
  status 11111111-1111-4111-8111-111111111111 31 0.84 | "$agent" statusline >/dev/null
fi

# Une session Claude ouverte depuis Relay écrit son journal et sa ligne d'état, comme la vraie.
mv "$HOME/.local/bin/claude" "$HOME/.local/bin/claude-faux"
{
  echo '#!/bin/bash'
  sed -n '/^status() {/,/^}/p' "$0"
  cat <<'FAUX'
id= prev=
for arg in "$@"; do
  case "$prev" in --session-id|--resume) id=$arg ;; esac
  prev=$arg
done
if [ -n "$id" ]; then
  dir="${CLAUDE_CONFIG_DIR:-$HOME/.claude}/projects/-demo-sessions"; mkdir -p "$dir"
  printf '{"type":"assistant","timestamp":"%s","cwd":"%s","sessionId":"%s","message":{"id":"msg_%s","role":"assistant","model":"claude-sonnet-5-6","usage":{"input_tokens":5200,"cache_read_input_tokens":388000,"cache_creation_input_tokens":24000,"output_tokens":9100}}}\n' \
    "$(date -u +%Y-%m-%dT%H:%M:%SZ)" "$PWD" "$id" "$id" >> "$dir/$id.jsonl"
  status "$id" 84 1.27 | "$HOME/.local/bin/relay-agent" statusline >/dev/null 2>&1
fi
exec "$HOME/.local/bin/claude-faux" "$@"
FAUX
} > "$HOME/.local/bin/claude"
chmod +x "$HOME/.local/bin/claude"

# --- De quoi conseiller : un réglage coûteux que l'app sait retirer, et des consignes trop longues.
[ -e "$HOME/.claude/settings.json" ] || printf '{\n  "theme": "auto",\n  "autoCompactEnabled": false\n}\n' > "$HOME/.claude/settings.json"
{
  echo '# Notes'
  i=1
  while [ "$i" -le 240 ]; do echo "- Règle de démonstration numéro $i."; i=$((i + 1)); done
} > "$HOME/projets/notes/CLAUDE.md"

# --- Serveurs MCP : utilisateur, local, projet, Codex. Les « valeurs » sont des mots sans valeur.
velo="$HOME/projets/atelier-velo"
factu="$HOME/projets/facturation"
cat > "$HOME/.claude.json" <<JSON
{
  "mcpServers": {
    "documentation": { "type": "http", "url": "https://docs.example.com/mcp", "headers": { "Authorization": "exemple" } },
    "agenda-atelier": { "command": "npx", "args": ["-y", "@example/agenda"], "env": { "AGENDA_URL": "exemple", "AGENDA_TOKEN": "exemple" } }
  },
  "projects": {
    "$velo": {
      "mcpServers": { "apercu-local": { "command": "node", "args": ["serveur.js"] } },
      "enabledMcpjsonServers": ["base-reservations"],
      "disabledMcpjsonServers": ["envoi-courriels"]
    }
  }
}
JSON
cat > "$velo/.mcp.json" <<'JSON'
{
  "mcpServers": {
    "base-reservations": { "command": "uvx", "args": ["example-sqlite", "--lecture-seule"] },
    "envoi-courriels": { "type": "http", "url": "https://courriel.example.com/mcp" }
  }
}
JSON
cat > "$factu/.mcp.json" <<'JSON'
{ "mcpServers": { "exports-comptables": { "command": "python3", "args": ["-m", "exports"], "env": { "EXPORT_DOSSIER": "exemple" } } } }
JSON
mkdir -p "$HOME/.codex" "$HOME/projets/notes/.codex"
cat > "$HOME/.codex/config.toml" <<'TOML'
[mcp_servers.recherche]
url = "https://recherche.example.com/mcp"
bearer_token_env_var = "RECHERCHE_TOKEN"

[mcp_servers.ancien-wiki]
command = "wiki-mcp"
enabled = false
TOML
# Un fichier abîmé, pour voir l'avertissement de lecture.
printf '[mcp_servers.brouillon\n' > "$HOME/projets/notes/.codex/config.toml"

# --- Skills
skill() { # dossier, nom, description
  mkdir -p "$1/$2"
  printf -- '---\nname: %s\ndescription: %s\n---\n\n# %s\n' "$2" "$3" "$2" > "$1/$2/SKILL.md"
}
s="$HOME/.claude/skills"
skill "$s" devis "Préparer un devis de réparation à partir d’une liste de pièces et d’un temps de main-d’œuvre, puis le relire avec le client"
skill "$s" relance-client "Rédiger une relance courtoise pour une facture en attente"
skill "$s" notes-de-version "Résumer les changements d’une version pour des personnes non techniques"
skill "$s" revue-de-code "Relire une modification avant de la fusionner"
skill "$s" captures "Prendre des captures d’écran d’une page en clair et en sombre"
skill "$s" traduction "Traduire les textes du site en anglais sans changer le ton"
skill "$s" sauvegarde "Vérifier que la dernière sauvegarde se restaure"
skill "$s" accessibilite "Contrôler les contrastes et la navigation au clavier"
skill "$s" photos-atelier "Redimensionner et nommer les photos de l’atelier"
skill "$s" inventaire "Mettre à jour le stock de pièces détachées"
skill "$HOME/.codex/skills" migrations "Écrire une migration de base réversible"
skill "$HOME/.codex/skills" tests "Ajouter un test de régression pour un défaut corrigé"
skill "$velo/.claude/skills" horaires "Modifier les horaires d’ouverture affichés sur le site"
skill "$factu/.agents/skills" tva "Vérifier le calcul de la TVA sur une facture d’exemple"

# --- Consignes
cat > "$HOME/.claude/CLAUDE.md" <<'MD'
# Mes consignes

- Répondre en français.
- Lancer les tests avant de dire qu’une tâche est terminée.
- Ne jamais écrire sur la branche principale.

## Style

Des phrases courtes, sans jargon. Les exemples utilisent toujours example.com.
MD
printf '# Consignes pour Codex\n\n- Proposer un plan avant toute modification.\n- Garder les changements petits.\n' > "$HOME/.codex/AGENTS.md"
cat > "$velo/CLAUDE.md" <<'MD'
# Atelier vélo

Site de réservation d’un atelier fictif.

## Commandes

    npm run dev     # aperçu local
    npm test        # tests

Les horaires sont dans `src/horaires.ts`.
MD
printf '# Atelier vélo\n\nMêmes règles que CLAUDE.md.\n' > "$velo/AGENTS.md"
printf '# Facturation\n\nLes montants sont en centimes, jamais en nombres à virgule.\n' > "$factu/CLAUDE.md"

# Ces fichiers ne doivent pas apparaître comme des modifications du projet de démonstration.
printf '.mcp.json\n.claude/\nCLAUDE.md\nAGENTS.md\n' >> "$velo/.git/info/exclude"
printf '.mcp.json\n.agents/\nCLAUDE.md\n' >> "$factu/.git/info/exclude"
printf '.codex/\n' >> "$HOME/projets/notes/.git/info/exclude"
