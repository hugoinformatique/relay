import { useCan } from "@/app/data";
import type { Schemas } from "@/lib/api";
import { client, useApi } from "@/lib/server";

export type SavedPrompt = Schemas["SavedPrompt"];

/** Rien à proposer avec un agent plus ancien. */
export function usePrompts(server: string) {
  const known = useCan(server)("prompts");
  return { known, ...useApi<SavedPrompt[]>(server, "prompts", known ? "/v1/prompts" : null) };
}

export const reload = (server: string) =>
  client.invalidateQueries({ queryKey: [server, "prompts"] });

export const inside = (path: string, project: string) =>
  path === project || path.startsWith(`${project}/`);

/**
 * Celles qu'on propose dans ces dossiers, contenant les mots tapés : d'abord celles du projet, puis
 * celles de partout. Celles d'un autre projet ne sont pas proposées.
 */
export function offered(prompts: SavedPrompt[], folders: string[], typed: string): SavedPrompt[] {
  const plain = (value: string) =>
    value.normalize("NFD").replace(/\p{M}/gu, "").toLocaleLowerCase("fr-FR");
  const words = plain(typed).split(/\s+/).filter(Boolean);
  const matching = prompts.filter(({ name, text }) => {
    const all = plain(`${name} ${text}`);
    return words.every((word) => all.includes(word));
  });
  const here = matching.filter(
    ({ project_path: project }) => project && folders.some((folder) => inside(folder, project)),
  );
  return [...here, ...matching.filter(({ project_path }) => !project_path)];
}

/** La demande choisie s'ajoute au brouillon, sans l'effacer. */
export const added = (draft: string, text: string): string =>
  draft.trim() ? `${draft.replace(/\s+$/, "")}\n\n${text}` : text;
