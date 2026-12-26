import { useQuery } from "@tanstack/react-query";
import type { ChatItem, Schemas, Session } from "@/lib/api";
import { api, client, useLink } from "@/lib/server";
import type { Failure } from "@/lib/transport";

export type Point = Schemas["Point"];
export type Points = Schemas["Points"];
export type PointDetail = Schemas["PointDetail"];

const path = (session: string) => `/v1/sessions/${session}/points`;

/** `marker` change à chaque nouvelle demande : l'agent vient alors de garder un état. */
export function usePoints(server: string, session: string, enabled: boolean, marker = "") {
  const online = useLink(server).state === "online";
  return useQuery<Points, Failure>({
    queryKey: [server, "points", session, marker],
    queryFn: () => api<Points>(server, "GET", path(session)),
    enabled: enabled && online,
    refetchOnMount: "always",
    placeholderData: (known) => known,
  });
}

export function usePoint(server: string, session: string, point: string) {
  return useQuery<PointDetail, Failure>({
    queryKey: [server, "point", session, point],
    queryFn: () => api<PointDetail>(server, "GET", `${path(session)}/${point}`),
    // Les fichiers ont pu bouger depuis la dernière lecture : on ne montre pas l'ancienne.
    gcTime: 0,
  });
}

export const restore = (server: string, session: string, point: string) =>
  api<Schemas["Restored"]>(server, "POST", `${path(session)}/${point}/restore`);

export const reread = (server: string) =>
  client.invalidateQueries({ queryKey: [server, "points"] });

export const keepsPoints = (session: Session) =>
  session.kind === "claude" || session.kind === "codex";

/** Comme l'agent : ni repères d'images, ni blancs en trop. */
const said = (text: string) =>
  text
    .replace(/\[Image #[^\]]*\]/g, "")
    .split(/\s+/)
    .filter(Boolean)
    .join(" ");

/** L'agent coupe le texte d'un point à 200 octets, à la frontière d'un caractère. */
const CUT = 197;
/** Un état est pris juste avant l'envoi : la demande arrive au journal dans la foulée. */
const BEFORE = 10_000;
const AFTER = 120_000;

function same(point: Point, item: ChatItem): boolean {
  if (item.content.type !== "user" || point.kind !== "request" || !point.text) return false;
  if (item.at_ms == null) return false;
  const late = item.at_ms - point.at_ms;
  if (late < -BEFORE || late > AFTER) return false;
  const kept = said(point.text);
  const asked = said(item.content.text);
  return new TextEncoder().encode(point.text).length >= CUT
    ? asked.startsWith(kept)
    : asked === kept;
}

/**
 * Le point de chaque demande, quand il n'y a aucun doute : une demande pour un point et un point pour
 * une demande. Sinon rien n'est proposé sur la demande, la liste suffit.
 */
export function anchors(points: Point[], items: ChatItem[]): Map<string, string> {
  const asked = items.filter((item) => item.content.type === "user");
  const found = new Map<string, string>();
  for (const item of asked) {
    const [point, ...others] = points.filter((one) => same(one, item));
    if (!point || others.length > 0) continue;
    if (asked.filter((other) => same(point, other)).length === 1) found.set(item.id, point.id);
  }
  return found;
}
