#!/usr/bin/env python3
"""Enregistre de vraies réponses de l'agent, servies ensuite aux tests et au mode démonstration.

Lance l'agent dans un home jetable rempli par `crates/relay-client/dev`, joue quelques demandes avec
le faux Claude Code, puis écrit chaque réponse dans apps/ios/Demo. Rien ne vient de la machine : ses
noms, chemins et capacités sont remplacés.

    cargo build -p relay-agent && apps/ios/scripts/record.py

Avec `--ajouter`, seules les réponses des écrans récents sont écrites, à la date des réponses déjà là.
"""

import base64
import getpass
import json
import os
import re
import shutil
import socket
import ssl
import subprocess
import sys
import tempfile
import time
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
OUT = ROOT / "apps/ios/Demo"
HOME = Path("/tmp/relay-ios-demo")
SHOWN = "/home/demo"
# Le faux outil propose un plan de trois lignes. La démonstration en montre un vrai.
PLAN = """# Créneaux du samedi

1. Lire `src/creneaux.ts` et relever les horaires de la semaine
2. Proposer le samedi dans le formulaire, de 9 h à 12 h
3. Griser un créneau dès qu'il est pris, sans recharger la page
4. Prévenir l'atelier par e-mail à chaque réservation
5. Vérifier avec les tests, puis sur un téléphone

## Ce qui ne change pas

- les horaires de la semaine
- la page des tarifs
"""


def environment():
    return {
        "HOME": str(HOME),
        "SHELL": "/bin/bash",
        "PATH": f"{HOME}/.outils:/usr/local/bin:/usr/bin:/bin",
        "LANG": "C.UTF-8",
        "RELAY_SYSTEM": str(HOME / ".machine"),
        "RELAY_SKILLS_BASE": f"file://{HOME}/.banques",
    }


def run(*command):
    return subprocess.run(command, env=environment(), cwd=HOME, check=True, capture_output=True, text=True).stdout


def stop():
    subprocess.run(["pkill", "-f", f"{HOME}/"], check=False)
    sock = HOME / ".local/state/relay/tmux.sock"
    if sock.exists():
        subprocess.run(["tmux", "-S", str(sock), "kill-server"], check=False, stderr=subprocess.DEVNULL)


def prepare():
    stop()
    shutil.rmtree(HOME, ignore_errors=True)
    tools = HOME / ".outils"
    tools.mkdir(parents=True)
    bodies = {name: "exit 1" for name in ("systemctl", "loginctl", "tailscale")}
    bodies["crontab"] = 'f="$HOME/.crontab"; if [ "$1" = -l ]; then cat "$f" 2>/dev/null; else cat > "$f"; fi'
    for name, body in bodies.items():
        (tools / name).write_text(f"#!/bin/sh\n{body}\n")
        (tools / name).chmod(0o755)
    with socket.create_server(("127.0.0.1", 0)) as free:
        port = free.getsockname()[1]
    config = HOME / ".config/relay"
    config.mkdir(parents=True)
    (config / "config.json").write_text(json.dumps({"port": port, "tailscale": False}))
    for script in ("demo.sh", "demo-usage.sh", "demo-skills.sh"):
        run("sh", str(ROOT / "crates/relay-client/dev" / script))
    binary = HOME / "relay-agent"
    shutil.copy(ROOT / "target/debug/relay-agent", binary)
    return port, run(str(binary), "install", "--device", "iPhone de démonstration", "--no-systemd")


class Agent:
    def __init__(self, port, token):
        self.base, self.token = f"https://127.0.0.1:{port}", token
        self.trust = ssl._create_unverified_context()

    def __call__(self, method, path, body=None):
        data = None if body is None else json.dumps(body).encode()
        request = urllib.request.Request(self.base + path, data, method=method)
        request.add_header("authorization", f"Bearer {self.token}")
        if data:
            request.add_header("content-type", "application/json")
        with urllib.request.urlopen(request, context=self.trust, timeout=20) as answer:
            text = answer.read()
        return json.loads(text) if text else None

    def until(self, path, ready, seconds=25):
        end = time.time() + seconds
        while True:
            value = self("GET", path)
            if ready(value):
                return value
            if time.time() > end:
                raise TimeoutError(f"{path} : {json.dumps(value)[:600]}")
            time.sleep(0.3)


def clean(value):
    text = json.dumps(value, ensure_ascii=False).replace(str(HOME), SHOWN)
    text = text.replace(socket.gethostname(), "atelier")
    return json.loads(text)


# Les réponses qui peuvent s'ajouter sans réenregistrer le reste.
RECENT = ("routines", "prompts", "points", "point", "search", "digest", "issues", "issue")


def features(agent, opened, projects):
    """Tâches programmées, demandes enregistrées, retour en arrière, recherche, résumé du jour et tickets."""
    velo = str(HOME / "projets/atelier-velo")
    facture = HOME / "projets/facturation"
    zone = "Europe/Paris"
    base = {"kind": "claude", "cwd": velo, "timezone": zone, "enabled": True}
    for name, extra in (
        ("Vérifier les liens du site", {"text": "Vérifie les liens du site et dis-moi ceux qui sont cassés.", "cwd": str(HOME / "projets/notes"),
                                        "rhythm": {"type": "weekly", "days": ["monday", "tuesday", "wednesday", "thursday", "friday"], "at": "08:30"}}),
        ("Bilan des factures", {"text": "Résume les factures du mois passé.", "cwd": str(facture),
                                "rhythm": {"type": "monthly", "day": 1, "at": "09:00"}}),
        ("Alléger les photos", {"text": "Compresse les nouvelles photos de l’atelier.", "enabled": False,
                                "rhythm": {"type": "weekly", "days": ["sunday"], "at": "18:00"}}),
    ):
        agent("POST", "/v1/routines", base | {"name": name} | extra)
    first = agent("GET", "/v1/routines")
    first = next(one for one in first if one["name"] == "Vérifier les liens du site")
    # Dans un dossier calme : ailleurs, le faux Claude reprendrait une conversation déjà écrite.
    agent("POST", f"/v1/routines/{first['id']}/run")
    done = agent.until("/v1/routines", lambda all: any(run["outcome"] == "done" for one in all for run in one["runs"]), 60)
    # Le passage fini, sa session n'a pas sa place dans la démonstration.
    for one in done:
        for passage in one["runs"]:
            if passage["session_id"]:
                agent("DELETE", f"/v1/sessions/{passage['session_id']}")
    save("routines", agent.until("/v1/routines", lambda all: not any(run["session_id"] for one in all for run in one["runs"])))

    for name, text, project in (
        ("Relire avant d’envoyer", "Relis tes changements, lance les tests et dis-moi ce qui reste à vérifier.", None),
        ("Expliquer simplement", "Explique-moi ce que tu viens de faire, sans jargon.", None),
        ("Photos de l’atelier", "Ajoute les nouvelles photos à la galerie, sans perte visible.", velo),
    ):
        agent("POST", "/v1/prompts", {"name": name, "text": text, "project_path": project})
    save("prompts", agent("GET", "/v1/prompts"))

    # Ce qui a changé depuis la demande : c'est ce qu'un retour déferait.
    (facture / "total.rs").write_text("fn total() {}\nfn arrondi(centimes: u64) -> u64 { (centimes + 50) / 100 }\n")
    (facture / "tva.rs").write_text("pub const TVA: u32 = 20;\n")
    session = opened["Totaux de facture"]
    points = agent.until(f"/v1/sessions/{session}/points", lambda p: p["items"])
    save("points", points)
    save("point", agent("GET", f"/v1/sessions/{session}/points/{points['items'][0]['id']}"))

    save("search", agent("GET", "/v1/search?q=tva"))
    day = time.strftime("%Y-%m-%d")
    save("digest", agent("GET", f"/v1/digest?day={day}&timezone={zone}"))
    issues = agent("GET", "/v1/issues?fresh=true")
    save("issues", issues)
    for repository in issues["repositories"]:
        for issue in repository["issues"]:
            save(f"issue-{issue['number']}", agent("GET", f"/v1/projects/{repository['projects'][0]}/issues/{issue['number']}"))


def merge(recorded, kept):
    """Ajoute aux réponses déjà là les seules récentes, ramenées à leur date."""
    now = json.loads((recorded / "recorded.json").read_text())["at_ms"]
    before = json.loads((kept / "recorded.json").read_text())["at_ms"]
    for file in recorded.glob("*.json"):
        if file.stem.split("-")[0] not in RECENT:
            continue
        text = re.sub(r'_ms": (\d{13})', lambda found: f'_ms": {int(found[1]) - now + before}', file.read_text())
        value = json.loads(text)
        if file.stem in ("points", "point"):
            # L'état a été pris juste avant la demande déjà enregistrée : c'est ainsi que l'app les rapproche.
            asked = next(item for item in json.loads((kept / "chat-demo-4.json").read_text())["items"] if item["content"]["type"] == "user")
            for point in value.get("items", [value]):
                point["at_ms"] = asked["at_ms"] - 200
        if file.stem == "digest":
            value["day"] = time.strftime("%Y-%m-%d", time.gmtime(before / 1000))
        (kept / file.name).write_text(json.dumps(value, ensure_ascii=False, indent=1) + "\n")
    health = json.loads((kept / "health.json").read_text())
    # Celles qui manquent seulement : sans systemd, le faux serveur n'annonce pas tout.
    known = health["capabilities"]
    health["capabilities"] = known + [one for one in json.loads((recorded / "health.json").read_text())["capabilities"] if one not in known]
    (kept / "health.json").write_text(json.dumps(health, ensure_ascii=False, indent=1) + "\n")


def save(name, value):
    (OUT / f"{name}.json").write_text(json.dumps(clean(value), ensure_ascii=False, indent=1) + "\n")


def main():
    global OUT
    kept = OUT
    if "--ajouter" in sys.argv:
        OUT = Path(tempfile.mkdtemp(prefix="relay-demo-"))
    OUT.mkdir(parents=True, exist_ok=True)
    port, printed = prepare()
    token = re.search(r'"token"\s*:\s*"([^"]+)"', printed)
    if not token:
        sys.exit(f"réponse d'installation inattendue : {printed[:400]}")
    agent = Agent(port, token.group(1))

    health = agent.until("/v1/health", lambda h: h["version"])
    health["host"] |= {"hostname": "atelier", "kernel": "6.12.0", "os": "Debian GNU/Linux 13", "cpus": 4, "arch": "x86_64", "uptime_s": 2_160_000}
    health |= {"cpu_percent": 18.0, "load_average": [0.62, 0.48, 0.4], "listening": ["127.0.0.1:7410", "100.64.0.9:7410"], "uptime_s": 860_000}
    health["memory"] = {"total_bytes": 8_321_499_136, "available_bytes": 5_141_231_616}
    health["disk"] = {"total_bytes": 84_825_604_096, "available_bytes": 51_002_867_712}
    save("health", health)

    agent("PUT", "/v1/roots", {"roots": [str(HOME / "projets")]})
    projects = agent.until("/v1/projects", lambda p: len(p) >= 3)
    save("projects", projects)
    for project in projects:
        name = project["name"]
        save(f"project-{name}", agent("GET", f"/v1/projects/{project['id']}"))
        if project["git"] and project["git"]["modified"]:
            save(f"changes-{name}", agent("GET", f"/v1/projects/{project['id']}/changes"))
        save(f"graph-{name}", agent("GET", f"/v1/projects/{project['id']}/graph?limit=40"))
        save(f"branches-{name}", agent("GET", f"/v1/projects/{project['id']}/branches"))

    velo = HOME / "projets/atelier-velo"
    names = [
        ("claude", "Réservation du samedi", velo, "autorisation"),
        ("claude", "Entretien d’hiver", HOME / "copies/entretien-hiver", "question"),
        ("claude", "Refonte des tarifs", velo, "plan"),
        ("claude", "Totaux de facture", HOME / "projets/facturation", "Vérifie les arrondis de la TVA"),
        ("shell", "Journal du serveur", HOME / "projets/facturation", None),
    ]
    opened = {}
    for kind, name, cwd, message in names:
        session = agent("POST", "/v1/sessions", {"kind": kind, "name": name, "cwd": str(cwd), "cols": 60, "rows": 32})
        opened[name] = session["id"]
        if message is None:
            continue
        chat = f"/v1/sessions/{session['id']}/chat"
        agent.until(chat, lambda c: c["state"] == "ready")
        agent("POST", f"{chat}/messages", {"text": message})
        asks = message in ("autorisation", "question", "plan")
        agent.until(chat, lambda c: bool(c["requests"]) if asks else (not c["busy"] and len(c["items"]) > 1))
        save(f"live-{message if asks else 'fin'}", agent("GET", "/v1/live"))
    ids = {value: f"demo-{index}" for index, value in enumerate(opened.values(), 1)}

    save("sessions", agent("GET", "/v1/sessions"))
    save("live", agent("GET", "/v1/live"))
    for name, session in opened.items():
        kind = next(entry for entry in names if entry[1] == name)
        if kind[0] == "claude":
            chat = agent("GET", f"/v1/sessions/{session}/chat")
            save(f"chat-{ids[session]}", chat)
            for sub in chat["agents"]:
                save(f"chat-{ids[session]}-{sub['id']}", agent("GET", f"/v1/sessions/{session}/chat/agents/{sub['id']}"))
    save("commands", agent("GET", f"/v1/sessions/{opened['Totaux de facture']}/chat/commands"))

    usage = agent.until("/v1/usage?days=30", lambda u: not u["indexing"] and u["accounts"])
    save("usage", usage)
    save("accounts", agent("GET", "/v1/accounts"))
    save("tools", agent("GET", "/v1/tools"))
    save("assistants", agent("GET", "/v1/assistants"))
    save("devices", agent("GET", "/v1/devices"))
    save("push", agent("GET", "/v1/push"))
    pulls = agent("GET", "/v1/pulls?fresh=true")
    save("pulls", pulls)
    for repository in pulls["repositories"]:
        for pull in repository["pulls"]:
            project = repository["projects"][0]
            save(f"pull-{pull['number']}", agent("GET", f"/v1/projects/{project}/pulls/{pull['number']}"))

    # Écran du terminal simple, tel que tmux l'a dessiné. Celui des sessions Claude Code se déduit de leur
    # conversation, à la largeur de l'iPhone.
    sock = HOME / ".local/state/relay/tmux.sock"
    shell = opened["Journal du serveur"]
    listed = run("tmux", "-S", str(sock), "list-panes", "-a", "-F", "#{session_name} #{pane_id}")
    pane = next(line.split()[1] for line in listed.splitlines() if shell in line)
    screen = run("tmux", "-S", str(sock), "capture-pane", "-p", "-e", "-t", pane).rstrip().replace("\n", "\r\n")
    screen = screen.replace(str(HOME), SHOWN).replace(f"{getpass.getuser()}@{socket.gethostname()}", "demo@atelier")
    save(f"screen-{ids[shell]}", {"screen": base64.b64encode(screen.encode()).decode()})

    features(agent, opened, projects)

    # Identifiants stables : les réponses se renvoient les unes aux autres.
    stable = dict(ids) | {project["id"]: f"projet-{project['name']}" for project in projects}
    for file in OUT.glob("*.json"):
        text = file.read_text()
        for known, short in stable.items():
            text = text.replace(known, short)
        file.write_text(re.sub(r'"(plan|output)": "# Créneaux(?:[^"\\]|\\.)*"', lambda found: f'"{found[1]}": {json.dumps(PLAN, ensure_ascii=False)}', text))
    save("recorded", {"at_ms": int(time.time() * 1000)})
    if OUT != kept:
        merge(OUT, kept)
        shutil.rmtree(OUT)
    print(f"{len(list(kept.glob('*.json')))} réponses dans {kept}")


if __name__ == "__main__":
    try:
        main()
    finally:
        stop()
