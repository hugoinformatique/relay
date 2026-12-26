#!/usr/bin/env node
// Modèles Swift de l'app iPhone, tirés du contrat de l'agent (api/openapi.json).
//   node apps/ios/scripts/types.mjs           réécrit le fichier
//   node apps/ios/scripts/types.mjs --check   échoue s'il n'est plus à jour
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../../..", import.meta.url));
const target = `${root}/apps/ios/RelayKit/Sources/RelayKit/API.swift`;
const { schemas } = JSON.parse(readFileSync(`${root}/api/openapi.json`, "utf8")).components;

/** Ce que l'iPhone lit ou envoie. Le reste du contrat ne concerne que l'app Mac. */
const roots = [
  "Health", "Live", "Session", "CreateSession", "RenameSession", "SwitchAccount", "Chat", "ChatCommand",
  "SendMessage", "SavedImage", "Queue", "AddToQueue", "SetQueue", "ChatReply", "ServerMessage", "ClientMessage", "Event", "Project", "ProjectDetail",
  "RemovedCopy", "Changes", "CommitChanges", "Graph", "Branch", "Pulls", "PullDetail", "ReviewPull", "MergePull", "Merged", "Usage", "Accounts",
  "Tool", "Assistant", "Job", "Device", "ClaimPairing", "DeviceCredentials", "ErrorBody", "PushStatus",
  "PushKey", "PushDevice", "PushActivity", "PushOutcome", "VoiceStatus", "SetVoice", "Transcript", "Port",
  "Routine", "RoutineSettings", "SavedPrompt", "PromptSettings", "Points", "PointDetail", "Restored", "SearchResults",
  "OpenConversation", "Digest", "Issues", "IssueDetail", "StartIssue",
];

/** Noms déjà pris par Swift ou SwiftUI. */
const renamed = { Port: "Site", Transport: "PortTransport", Event: "ServerEvent", Commit: "GitCommit", Point: "RestorePoint", Digest: "DayDigest", Issue: "Ticket" };
const reserved = new Set(["default", "case", "public", "private", "protocol", "operator", "in", "is", "as", "self", "extension", "import"]);
const typeName = (name) => renamed[name] ?? name;
const camel = (name) => name.replace(/_([a-z0-9])/g, (_, letter) => letter.toUpperCase());
const pascal = (name) => camel(`_${name}`);
/** Un contenu imbriqué ne doit pas cacher un type du contrat. */
const nested = (tag) => (pascal(tag) in schemas ? `${pascal(tag)}Body` : pascal(tag));
const word = (name) => (reserved.has(name) ? `\`${name}\`` : name);

const refOf = (schema) => schema.$ref?.split("/").at(-1);
const tagOf = (schema) => schema.properties?.type?.enum?.[0];
const nullable = (schema) =>
  (Array.isArray(schema.type) && schema.type.includes("null")) ||
  (schema.oneOf ?? schema.anyOf ?? []).some((one) => one.type === "null");
const isUnion = (schema) =>
  (schema.oneOf ?? []).length > 0 && schema.oneOf.every((one) => tagOf(one) || one.allOf?.some(tagOf));

const wanted = new Map();
function need(name) {
  if (wanted.has(name)) return;
  if (!schemas[name]) throw new Error(`type inconnu dans le contrat : ${name}`);
  wanted.set(name, schemas[name]);
  const visit = (node) => {
    if (Array.isArray(node)) node.forEach(visit);
    else if (node && typeof node === "object") {
      if (node.$ref) need(refOf(node));
      Object.values(node).forEach(visit);
    }
  };
  visit(schemas[name]);
}
roots.forEach(need);

function swiftType(schema) {
  if (schema.$ref) return typeName(refOf(schema));
  const branches = (schema.oneOf ?? schema.anyOf ?? schema.allOf ?? []).filter((one) => one.type !== "null");
  if (branches.length === 1) return swiftType(branches[0]);
  const type = [schema.type].flat().find((one) => one !== "null");
  if (type === "array") return `[${swiftType(schema.items)}]`;
  if (type === "object") return `[String: ${swiftType(schema.additionalProperties)}]`;
  const simple = { string: "String", integer: "Int", boolean: "Bool", number: "Double" }[type];
  if (!simple) throw new Error(`forme non gérée : ${JSON.stringify(schema)}`);
  return simple;
}

/** Valeur d'un champ que l'agent omet quand il n'a rien à dire. */
function fallback(type, schema) {
  if (type.startsWith("[")) return type.includes(": ") ? "[:]" : "[]";
  if (type in { Int: 1, Double: 1 }) return String(schema.default ?? 0);
  if (type === "Bool") return String(schema.default ?? false);
  if (type === "String") return '""';
  return null;
}

const comment = (text, pad) =>
  text ? text.trim().split("\n").map((line) => `${pad}/// ${line}`.trimEnd() + "\n").join("") : "";

function fieldsOf(schema) {
  const parts = schema.allOf ? schema.allOf.map((one) => (one.$ref ? schemas[refOf(one)] : one)) : [schema];
  return parts.flatMap((part) =>
    Object.entries(part.properties ?? {})
      .filter(([name, value]) => !(name === "type" && value.enum?.length === 1))
      .map(([name, value]) => {
        const type = swiftType(value);
        const given = (part.required ?? []).includes(name);
        const optional = nullable(value);
        const value0 = given || optional ? null : fallback(type, value);
        return {
          json: name, name: camel(name), type, doc: value.description,
          optional: optional || (!given && value0 === null), fallback: value0,
        };
      }),
  );
}

function struct(name, schema, pad = "") {
  const fields = fieldsOf(schema);
  const inner = `${pad}  `;
  const identity = fields.some((field) => field.name === "id" && ["String", "ToolId"].includes(field.type)) ? ", Identifiable" : "";
  let out = `${comment(schema.description, pad)}${pad}public struct ${name}: Codable, Hashable, Sendable${identity} {\n`;
  for (const field of fields) {
    out += `${comment(field.doc, inner)}${inner}public var ${word(field.name)}: ${field.type}${field.optional ? "?" : ""}\n`;
  }
  const parameters = fields.map((field) => {
    const preset = field.optional ? " = nil" : field.fallback ? ` = ${field.fallback}` : "";
    return `${word(field.name)}: ${field.type}${field.optional ? "?" : ""}${preset}`;
  });
  out += `\n${inner}public init(${parameters.join(", ")}) {\n`;
  for (const { name } of fields) out += `${inner}  self.${name} = ${word(name)}\n`;
  out += `${inner}}\n`;
  if (fields.some((field) => field.name !== field.json || field.fallback)) {
    out += `\n${inner}enum CodingKeys: String, CodingKey {\n`;
    for (const { name, json } of fields) out += `${inner}  case ${word(name)}${name === json ? "" : ` = "${json}"`}\n`;
    out += `${inner}}\n`;
  }
  if (fields.some((field) => field.fallback)) {
    out += `\n${inner}public init(from decoder: any Decoder) throws {\n${inner}  let box = try decoder.container(keyedBy: CodingKeys.self)\n`;
    for (const { name, type, optional, fallback } of fields) {
      const call = optional || fallback ? "decodeIfPresent" : "decode";
      const end = fallback ? ` ?? ${fallback}` : "";
      out += `${inner}  ${name} = try box.${call}(${type}.self, forKey: .${name})${end}\n`;
    }
    out += `${inner}}\n`;
  }
  return `${out}${pad}}\n`;
}

/** Une valeur que cette version ne connaît pas encore se lit `unknown`, sans faire échouer la réponse. */
function choice(name, schema) {
  const values = schema.enum ?? schema.oneOf.map((one) => one.enum[0]);
  let out = `${comment(schema.description, "")}public enum ${name}: String, Codable, Hashable, Sendable, CaseIterable {\n`;
  for (const value of values) {
    const swift = camel(value);
    out += `  case ${word(swift)}${swift === value ? "" : ` = "${value}"`}\n`;
  }
  const safe = values.includes("unknown");
  if (!safe) out += "  /// Valeur d'un agent plus récent.\n  case unknown\n";
  out += `\n  public init(from decoder: any Decoder) throws {\n    self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown\n  }\n}\n`;
  return out;
}

function union(name, schema) {
  const cases = schema.oneOf.map((one) => {
    const tag = tagOf(one) ?? one.allOf.map(tagOf).find(Boolean);
    const shared = one.allOf?.find((part) => part.$ref);
    const empty = !shared && fieldsOf(one).length === 0;
    return { tag, one, payload: shared ? typeName(refOf(shared)) : empty ? null : nested(tag), own: !shared && !empty };
  });
  let out = `${comment(schema.description, "")}public enum ${name}: Codable, Hashable, Sendable {\n`;
  for (const { tag, payload, one } of cases) {
    out += `${comment(one.description, "  ")}  case ${word(camel(tag))}${payload ? `(${payload})` : ""}\n`;
  }
  out += "  /// Forme d'un agent plus récent.\n  case unknown\n";
  for (const { tag, one, own } of cases) if (own) out += `\n${struct(nested(tag), { ...one, description: undefined }, "  ")}`;
  out += "\n  private enum Tag: String, CodingKey { case type }\n\n  public init(from decoder: any Decoder) throws {\n";
  out += "    switch try decoder.container(keyedBy: Tag.self).decode(String.self, forKey: .type) {\n";
  for (const { tag, payload } of cases) {
    out += `    case "${tag}": self = .${camel(tag)}${payload ? `(try ${payload}(from: decoder))` : ""}\n`;
  }
  out += "    default: self = .unknown\n    }\n  }\n\n  public func encode(to encoder: any Encoder) throws {\n    var box = encoder.container(keyedBy: Tag.self)\n    switch self {\n";
  for (const { tag, payload } of cases) {
    out += payload
      ? `    case .${camel(tag)}(let value):\n      try box.encode("${tag}", forKey: .type)\n      try value.encode(to: encoder)\n`
      : `    case .${camel(tag)}: try box.encode("${tag}", forKey: .type)\n`;
  }
  return `${out}    case .unknown: try box.encode("unknown", forKey: .type)\n    }\n  }\n}\n`;
}

const isChoice = (schema) => schema.enum || (schema.oneOf ?? []).length > 0 && schema.oneOf.every((one) => one.enum);
const parts = [...wanted]
  .sort(([a], [b]) => (typeName(a) < typeName(b) ? -1 : 1))
  .map(([name, schema]) => {
    if (isChoice(schema)) return choice(typeName(name), schema);
    if (isUnion(schema)) return union(typeName(name), schema);
    return struct(typeName(name), schema);
  });
const content = `// Écrit par apps/ios/scripts/types.mjs d'après api/openapi.json. Ne pas modifier à la main.\n\n${parts.join("\n")}`;

if (process.argv.includes("--check")) {
  if (readFileSync(target, "utf8") !== content) {
    console.error("API.swift n'est plus à jour : node apps/ios/scripts/types.mjs");
    process.exit(1);
  }
} else {
  writeFileSync(target, content);
  console.log(`${wanted.size} types dans ${target.slice(root.length)}`);
}
