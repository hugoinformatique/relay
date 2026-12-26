#!/usr/bin/env node
// Les notes de version viennent d'un seul fichier, releases/notes.json : les deux apps, la Release GitHub
// et le manifeste de mise à jour les tirent de là.
//
//   node scripts/notes.mjs check            valide le fichier, qui doit décrire la version courante
//   node scripts/notes.mjs release X.Y.Z    texte Markdown de la Release GitHub
//   node scripts/notes.mjs manifest X.Y.Z   JSON compact de la version, pour latest.json
//
// RELAY_NOTES remplace le fichier lu, pour les essais.
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
const FILE = process.env.RELAY_NOTES ?? `${root}releases/notes.json`;

const KINDS = { new: "Nouveautés", better: "Amélioré", fixed: "Corrigé", security: "Sécurité" };
const PLATFORMS = ["mac", "iphone"];

function stop(message) {
  console.error(message);
  process.exit(1);
}

function read() {
  try {
    return JSON.parse(readFileSync(FILE, "utf8"));
  } catch (error) {
    return stop(`${FILE} illisible : ${error.message}`);
  }
}

const numbers = (version) =>
  /^\d+\.\d+\.\d+$/.test(version ?? "") ? version.split(".").map(Number) : undefined;
const older = (a, b) => {
  const at = a.findIndex((part, index) => part !== b[index]);
  return at >= 0 && a[at] < b[at];
};

function problems(releases) {
  const found = [];
  if (!Array.isArray(releases) || releases.length === 0) return ["Il faut un tableau de versions."];
  const keys = (value, allowed, where) => {
    for (const key of Object.keys(value)) {
      if (!allowed.includes(key)) found.push(`${where} : champ inconnu « ${key} »`);
    }
  };
  // Les limites des apps sont les mêmes, sauf le compte des mots : voir notes.ts et News.swift.
  const text = (value, max, where, title) => {
    if (typeof value !== "string" || !value.trim()) return void found.push(`${where} : texte absent`);
    if (value.length > max) found.push(`${where} : ${value.length} caractères, ${max} au plus`);
    if (title && /[.…]$/.test(value)) found.push(`${where} : pas de point final`);
    if (/[—–]/.test(value)) found.push(`${where} : pas de tiret long`);
    if (/\p{Extended_Pictographic}/u.test(value)) found.push(`${where} : pas d'emoji`);
  };
  let previous;
  for (const [index, release] of releases.entries()) {
    const where = release?.version ?? `version n° ${index + 1}`;
    keys(release ?? {}, ["version", "date", "title", "items"], where);
    const version = numbers(release?.version);
    if (!version) found.push(`${where} : numéro attendu en X.Y.Z`);
    else if (previous && !older(version, previous)) {
      found.push(`${where} : la plus récente d'abord, sans doublon`);
    }
    previous = version ?? previous;
    const date = release?.date;
    if (!/^\d{4}-\d{2}-\d{2}$/.test(date ?? "") || Number.isNaN(Date.parse(date))) {
      found.push(`${where} : date attendue en AAAA-MM-JJ`);
    }
    text(release?.title, 100, `${where}, titre`, true);
    const items = release?.items;
    if (!Array.isArray(items) || items.length === 0 || items.length > 30) {
      found.push(`${where} : de 1 à 30 éléments`);
      continue;
    }
    for (const [at, item] of items.entries()) {
      const here = `${where}, élément ${at + 1}`;
      keys(item ?? {}, ["kind", "on", "title", "body", "open"], here);
      if (!Object.hasOwn(KINDS, item?.kind)) found.push(`${here} : genre inconnu « ${item?.kind} »`);
      const on = item?.on;
      if (!Array.isArray(on) || !on.length || on.some((one) => !PLATFORMS.includes(one))) {
        found.push(`${here} : « on » attend mac, iphone ou les deux`);
      }
      text(item?.title, 60, `${here}, titre`, true);
      if (`${item?.title ?? ""}`.trim().split(/\s+/).length > 6) {
        found.push(`${here}, titre : six mots au plus`);
      }
      text(item?.body, 160, `${here}, texte`);
      if (item?.open !== undefined && !/^[a-z-]{1,40}$/.test(item.open)) {
        found.push(`${here} : « open » est un nom en minuscules`);
      }
    }
  }
  return found;
}

function markdown(release) {
  const parts = [release.title];
  for (const [kind, heading] of Object.entries(KINDS)) {
    const items = release.items.filter((item) => item.kind === kind);
    if (!items.length) continue;
    const lines = items.map((item) => {
      const only = item.on.length === 1 ? ` (${item.on[0] === "mac" ? "Mac" : "iPhone"})` : "";
      return `- **${item.title}**${only} : ${item.body}`;
    });
    parts.push(`## ${heading}\n\n${lines.join("\n")}`);
  }
  parts.push(readFileSync(`${root}.github/release-notes.md`, "utf8").trim());
  return `${parts.join("\n\n")}\n`;
}

const [command, version] = process.argv.slice(2);
const releases = read();
const found = problems(releases);
if (found.length) stop(found.join("\n"));

const of = (wanted) =>
  releases.find((release) => release.version === wanted) ??
  stop(`${FILE} ne décrit pas la version ${wanted ?? "demandée"}.`);

if (command === "check") {
  const current = execFileSync(`${root}scripts/version.sh`, { encoding: "utf8" }).trim();
  of(current);
  console.log(`Notes de version en ordre, ${current} comprise.`);
} else if (command === "release") {
  process.stdout.write(markdown(of(version)));
} else if (command === "manifest") {
  process.stdout.write(JSON.stringify(of(version)));
} else {
  stop("Usage : notes.mjs check | release X.Y.Z | manifest X.Y.Z");
}
