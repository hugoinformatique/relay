import type { components } from "./openapi";
import type { SetupState, Via } from "./transport";

export type Schemas = components["schemas"];
export type Session = Schemas["Session"];
export type SessionKind = Schemas["SessionKind"];
export type Project = Schemas["Project"];
export type ProjectDetail = Schemas["ProjectDetail"];
export type Port = Schemas["Port"];
export type Tool = Schemas["Tool"];
export type ToolId = Schemas["ToolId"];
export type Account = Schemas["Account"];
export type Job = Schemas["Job"];
export type Chat = Schemas["Chat"];
export type ChatItem = Schemas["ChatItem"];
export type ChatTool = Schemas["ChatTool"];
export type ChatAgent = Schemas["ChatAgent"];
export type ChatRequest = Schemas["ChatRequest"];
export type ChatReply = Schemas["ChatReply"];
export type ChatCommand = Schemas["ChatCommand"];
export type Need = Schemas["Need"];
export type Needs = Schemas["Needs"];
export type Guard = Schemas["Guard"];
export type Measure = Schemas["Measure"];
export type PublicPort = Schemas["PublicPort"];
export type Security = Schemas["Security"];
export type Pull = Schemas["Pull"];
export type PullDetail = Schemas["PullDetail"];
export type Pulls = Schemas["Pulls"];

export interface Target {
  host: string;
  port: number;
  user: string;
}

export type SetupStep = "network" | "agent" | "secure" | "tools" | "verify" | "done";

export interface Server {
  id: string;
  name: string;
  target: Target;
  host_fingerprint: string;
  accepted: "open" | "password" | "key";
  step: SetupStep;
  tailscale: string[];
  agent: { port: number; fingerprint: string; device_id: string } | null;
}

/** Apparence de l'app : celle du Mac, ou une imposée. */
export type Appearance = "system" | "light" | "dark";

export interface AppState {
  servers: Server[];
  version: string;
  device: string;
  appearance: Appearance;
  /** Installer les nouvelles versions de l'app sans demander. */
  auto_update: boolean;
  /** Dernière version dont les nouveautés ont été montrées, `null` avant la première. */
  seen_version: string | null;
}

/** Code montré à un iPhone pour le relier au serveur. */
export interface PhonePairing {
  link: string;
  /** Chemin SVG des modules sombres, sur `size` modules de côté. */
  qr: { size: number; path: string };
  code: string;
  expires_at_ms: number;
}

/** Offre d'un hébergeur. Un prix `null` est inconnu, ou lu il y a trop longtemps. */
export interface Offer {
  provider: string;
  plan: string;
  vcpus: number;
  ram_gb: number;
  disk_gb: number;
  arm: boolean;
  /** Prix mensuel payé au début, TTC. */
  monthly_cents: number | null;
  /** Prix mensuel ensuite, s'il change. */
  renewal_cents: number | null;
  commitment_months: number;
  setup_cents: number | null;
  price_read_at_ms: number | null;
  stock: "available" | "sold_out" | "unknown";
  regions: string[];
  url: string;
  paid_link: boolean;
}

export interface Offers {
  checked_at_ms: number;
  offers: Offer[];
}

/** État d'un fournisseur d'IA, lu sur sa page de statut. */
export interface Service {
  id: string;
  name: string;
  vendor: string;
  page: string | null;
  /** Relay sait lire cette page. Sinon, seul son lien est proposé. */
  readable: boolean;
  /** `null` : inconnu, jamais « tout va bien ». */
  level: "operational" | "maintenance" | "degraded" | "partial_outage" | "major_outage" | null;
  incidents: ServiceIncident[];
  read_at_ms: number | null;
}

export interface ServiceIncident {
  name: string;
  phase: "investigating" | "identified" | "monitoring" | "maintenance" | "other";
  /** L'incident touche ce dont dépend l'outil. `null` : le fournisseur ne le dit pas. */
  direct: boolean | null;
  started_at: string | null;
  updated_at: string | null;
  message: string | null;
}

export interface Probe {
  fingerprint: string;
  algorithm: string;
  known: boolean;
  password: boolean;
  key: boolean;
  open: boolean;
}

export type Credential =
  | { kind: "automatic" }
  | { kind: "password"; password: string }
  | { kind: "key_file"; path: string; passphrase: string | null };

export interface Facts {
  arch: string;
  host: string;
  user: string;
  root: boolean;
  home: string;
  distro: string | null;
  memory_mb: number | null;
  disk_free_mb: number | null;
  systemd: boolean;
  sudo: boolean;
  tailscale: boolean;
  tailscale_ips: string[];
  agent: boolean;
}

export interface Network {
  local_installed: boolean;
  local_running: boolean;
  remote_installed: boolean;
  remote_running: boolean;
  reachable: boolean;
}

export interface InstallPlan {
  steps: { id: "send" | "install" | "clean"; commands: string[]; details: string[] }[];
  size: number;
  notes: string[];
}

export interface AgentVersion {
  installed: string;
  bundled: string;
  update_available: boolean;
}

export type Progress = Record<string, SetupState>;
export type { Via };
