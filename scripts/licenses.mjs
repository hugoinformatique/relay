#!/usr/bin/env node
// Rassemble les licences de tout ce que Relay embarque dans THIRD-PARTY-LICENSES.txt.
//   node scripts/licenses.mjs           réécrit le fichier
//   node scripts/licenses.mjs --check   échoue s'il n'est plus à jour
//
// Couvre l'agent Linux, la coque Mac, l'interface et le tmux embarqué, sans les outils de développement.
// Demande cargo dans le PATH (scripts/env.sh) et `npm ci` dans apps/desktop.
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const output = join(root, "THIRD-PARTY-LICENSES.txt");
const APACHE = "Apache-2.0";

const stop = (message) => {
  console.error(message);
  process.exit(1);
};
const byName = (a, b) => (a < b ? -1 : a > b ? 1 : 0);
const clean = (text) => text.replaceAll("\r\n", "\n").replace(/[ \t]+$/gm, "").trim();

/** Textes de licence et avis joints à un paquet. */
function texts(folder, names) {
  return readdirSync(folder)
    .filter((name) => names.test(name))
    .sort(byName)
    .flatMap((name) => {
      try {
        return [clean(readFileSync(join(folder, name), "utf8"))];
      } catch (error) {
        if (error.code === "EISDIR") return [];
        throw error;
      }
    });
}

const LICENSE = /^(licen[cs]e|copying|copyright|notice|unlicense)/i;
const NOTICE = /^notice/i;

/** Le paquet laisse-t-il choisir Apache-2.0 ? Son texte, commun à tous, n'est alors donné qu'une fois. */
function offersApache(license) {
  return !/ AND |WITH/.test(license) && license.split(/ OR |\s*\/\s*/).includes(APACHE);
}

/** Paquets Rust réellement liés à un programme : ni tests, ni scripts de compilation. */
function crates(manifest, program, targets) {
  const found = new Map();
  for (const target of targets) {
    const metadata = JSON.parse(
      execFileSync(
        "cargo",
        ["metadata", "--format-version", "1", "--locked", "--filter-platform", target, "--manifest-path", join(root, manifest)],
        { maxBuffer: 1 << 28, stdio: ["ignore", "pipe", "inherit"] },
      ),
    );
    const packages = new Map(metadata.packages.map((item) => [item.id, item]));
    const nodes = new Map(metadata.resolve.nodes.map((node) => [node.id, node]));
    const queue = [metadata.packages.find((item) => item.name === program).id];
    const seen = new Set(queue);
    for (const id of queue) {
      const item = packages.get(id);
      // `source` est nul pour les paquets de ce dépôt.
      if (item.source) {
        const license = item.license ?? stop(`${item.name} : licence non déclarée.`);
        const apache = offersApache(license);
        found.set(id, {
          name: `${item.name} ${item.version}`,
          license,
          link: item.repository ?? `https://crates.io/crates/${item.name}`,
          apache,
          texts: texts(dirname(item.manifest_path), apache ? NOTICE : LICENSE),
        });
      }
      for (const { pkg, dep_kinds } of nodes.get(id).deps) {
        if (!seen.has(pkg) && dep_kinds.some(({ kind }) => kind === null)) {
          seen.add(pkg);
          queue.push(pkg);
        }
      }
    }
  }
  return [...found.values()];
}

function modules() {
  const desktop = join(root, "apps/desktop");
  const lock = JSON.parse(readFileSync(join(desktop, "package-lock.json"), "utf8"));
  return Object.entries(lock.packages)
    .filter(([path, item]) => path && !item.dev && !item.devOptional && !item.optional && !item.peer)
    .map(([path, item]) => {
      const folder = join(desktop, path);
      if (!existsSync(folder)) stop(`${path} manque : lancez npm ci dans apps/desktop.`);
      const name = path.split("node_modules/").at(-1);
      const license = item.license ?? stop(`${name} : licence non déclarée.`);
      const apache = offersApache(license);
      return {
        name: `${name} ${item.version}`,
        license,
        link: `https://www.npmjs.com/package/${name}`,
        apache,
        texts: texts(folder, apache ? NOTICE : LICENSE),
      };
    });
}

/** Ce qui n'a pas de gestionnaire de paquets. Les versions suivent build-tmux.sh et toolchain.txt. */
function others() {
  const script = readFileSync(join(root, "scripts/build-tmux.sh"), "utf8");
  const version = (name) => script.match(new RegExp(`/${name}-([^/]+)\\.tar\\.gz`))?.[1] ?? stop(`Version de ${name} introuvable.`);
  const text = (name) => [clean(readFileSync(join(root, `scripts/licenses/${name}.txt`), "utf8"))];
  return [
    { name: `tmux ${version("tmux")}`, license: "ISC", link: "https://github.com/tmux/tmux", texts: text("tmux") },
    { name: `libevent ${version("libevent")}`, license: "BSD-3-Clause", link: "https://libevent.org", texts: text("libevent") },
    { name: `ncurses ${version("ncurses")}`, license: "X11-distribute-modifications-variant", link: "https://invisible-island.net/ncurses", texts: text("ncurses") },
    { name: "musl", license: "MIT", link: "https://musl.libc.org", texts: text("musl") },
    { name: "Rust standard library", license: "MIT OR Apache-2.0", link: "https://github.com/rust-lang/rust", apache: true, texts: [] },
    { name: "Lobe Icons", license: "MIT", link: "https://github.com/lobehub/lobe-icons", texts: text("lobe-icons") },
  ];
}

const parts = [
  ...crates("Cargo.toml", "relay-agent", ["x86_64-unknown-linux-musl", "aarch64-unknown-linux-musl"]),
  ...crates("apps/desktop/src-tauri/Cargo.toml", "relay-desktop", ["aarch64-apple-darwin", "x86_64-apple-darwin"]),
  ...modules(),
  ...others(),
];
const unique = [...new Map(parts.map((part) => [part.name, part])).values()].sort((a, b) => byName(a.name, b.name));

const shared = new Map();
for (const part of unique) {
  for (const text of new Set(part.texts)) shared.set(text, [...(shared.get(text) ?? []), part.name]);
}
const bare = unique.filter((part) => !part.apache && part.texts.length === 0);
const line = "=".repeat(80);
const content = [
  "THIRD-PARTY SOFTWARE IN RELAY",
  "",
  "Relay is licensed under the Apache License 2.0, see LICENSE. It includes the software listed below, under",
  "its own licenses. When a component offers a choice that includes Apache-2.0, Relay uses it under Apache-2.0.",
  "",
  "Written by scripts/licenses.mjs. Do not edit by hand.",
  "",
  ...unique.map(({ name, license, link }) => `- ${name} (${license}) ${link}`),
  "",
  line,
  "Apache License 2.0",
  line,
  "",
  clean(readFileSync(join(root, "LICENSE"), "utf8")),
  ...[...shared].flatMap(([text, names]) => ["", line, names.join(", "), line, "", text]),
  ...(bare.length > 0
    ? ["", line, "Components published without a license file, under the license named in the list", line, ""]
    : []),
  ...bare.map(({ name, license, link }) => `- ${name} (${license}) ${link}`),
  "",
].join("\n");

if (process.argv.includes("--check")) {
  const current = existsSync(output) ? readFileSync(output, "utf8") : "";
  if (current !== content) stop("THIRD-PARTY-LICENSES.txt n'est plus à jour : node scripts/licenses.mjs");
  console.log(`${unique.length} composants, licences à jour`);
} else {
  writeFileSync(output, content);
  console.log(`${unique.length} composants, ${shared.size} textes`);
}
