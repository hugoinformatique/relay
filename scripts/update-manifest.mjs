#!/usr/bin/env node
// Prépare le fichier latest.json lu par l'app, après avoir vérifié la signature de l'archive.
//
//   node scripts/update-manifest.mjs --archive Relay.app.tar.gz --version 0.2.0 \
//     --url https://exemple.org/relay/Relay_0.2.0.app.tar.gz --arch universal --out latest.json
//
// La clé publique vient de RELAY_UPDATE_PUBKEY, celle inscrite dans l'app. La signature est lue à côté
// de l'archive (.sig). Une signature qui ne correspond pas serait refusée par toutes les apps installées.
import { createHash, createPublicKey, verify } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { parseArgs } from "node:util";

const { values } = parseArgs({
  options: {
    archive: { type: "string" },
    version: { type: "string" },
    url: { type: "string" },
    arch: { type: "string", default: "aarch64" },
    notes: { type: "string", default: "" },
    out: { type: "string", default: "latest.json" },
  },
});

function stop(message) {
  console.error(message);
  process.exit(1);
}

const TARGETS = {
  aarch64: ["darwin-aarch64"],
  x86_64: ["darwin-x86_64"],
  universal: ["darwin-aarch64", "darwin-x86_64"],
};
const pubkey = process.env.RELAY_UPDATE_PUBKEY?.trim();
if (!pubkey) stop("RELAY_UPDATE_PUBKEY est vide.");
if (!values.archive || !values.version || !values.url) stop("Il manque --archive, --version ou --url.");
if (!/^\d+\.\d+\.\d+$/.test(values.version)) stop(`Version invalide : ${values.version}`);
if (!values.url.startsWith("https://")) stop("L'app n'accepte que des adresses https.");
if (!(values.arch in TARGETS)) stop(`Architecture inconnue : ${values.arch}`);

// Tauri emballe en base64 les fichiers texte de minisign : un commentaire, puis la donnée utile.
const lines = (text) => Buffer.from(text, "base64").toString("utf8").split("\n");
const signature = readFileSync(`${values.archive}.sig`, "utf8").trim();
const [, encoded, comment, sealed] = lines(signature);
const key = Buffer.from(lines(pubkey)[1] ?? "", "base64");
const detail = Buffer.from(encoded ?? "", "base64");
if (key.length !== 42 || detail.length !== 74) stop("Clé publique ou signature illisible.");
if (!key.subarray(2, 10).equals(detail.subarray(2, 10))) {
  stop("L'archive est signée par une autre clé que celle inscrite dans l'app.");
}

const ed25519 = createPublicKey({
  key: Buffer.concat([Buffer.from("302a300506032b6570032100", "hex"), key.subarray(10)]),
  format: "der",
  type: "spki",
});
const archive = readFileSync(values.archive);
const hashed = detail.subarray(0, 2).toString() === "ED";
const message = hashed ? createHash("blake2b512").update(archive).digest() : archive;
const trusted = Buffer.from((comment ?? "").replace(/^trusted comment: /, ""));
const valid =
  verify(null, message, ed25519, detail.subarray(10)) &&
  verify(
    null,
    Buffer.concat([detail.subarray(10), trusted]),
    ed25519,
    Buffer.from(sealed ?? "", "base64"),
  );
if (valid && !`${trusted}`.split("\t").includes(`version:${values.version}`)) {
  stop(`L'archive n'a pas été signée pour la version ${values.version}. L'app la refuserait.`);
}
if (!valid) stop("Signature invalide : l'archive a changé depuis sa signature.");

const entry = { signature, url: values.url };
const manifest = {
  version: values.version,
  notes: values.notes,
  pub_date: new Date().toISOString(),
  platforms: Object.fromEntries(TARGETS[values.arch].map((target) => [target, entry])),
};
writeFileSync(values.out, `${JSON.stringify(manifest, null, 2)}\n`);
console.log(`${values.out} : version ${values.version}, signature vérifiée`);
