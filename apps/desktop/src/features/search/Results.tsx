import { Command } from "cmdk";
import { KindIcon } from "@/features/tools/icons";
import type { Project } from "@/lib/api";
import { date } from "@/lib/format";
import { t } from "@/lib/text";
import { Spinner } from "@/ui";
import type { Found, useSearch } from "./search";
import css from "./search.module.css";

const text = t.search;
/** Début de la valeur d'une ligne trouvée : le filtre de la palette la laisse passer, en dernier. */
export const FOUND = "trouve ";
/** Ce qui précède les mots trouvés, pour qu'ils restent visibles dans une fenêtre étroite. */
const LEAD = 40;

const tail = (before: string) => {
  const letters = [...before];
  return letters.length > LEAD ? `…${letters.slice(-LEAD).join("")}` : before;
};

/** Les conversations qui contiennent les mots, sous les commandes. */
export function Results({
  search,
  projects,
  onSelect,
}: {
  search: ReturnType<typeof useSearch>;
  projects: Project[];
  onSelect: (found: Found) => void;
}) {
  const { data, error, pending } = search;
  if (!search.active) return null;
  if (pending) {
    return (
      <p className={css.note} role="status">
        <Spinner /> {text.searching}
      </p>
    );
  }
  if (error) {
    const { what, fix } = t.failure(error.code);
    return (
      <p className={css.note} role="alert">
        {what}. {fix}
      </p>
    );
  }
  if (!data) return null;
  return (
    <>
      {data.conversations.length > 0 ? (
        <Command.Group heading={text.heading}>
          {data.conversations.map((found) => (
            <Row
              key={`${found.kind} ${found.account_id} ${found.conversation_id}`}
              found={found}
              projects={projects}
              onSelect={() => onSelect(found)}
            />
          ))}
        </Command.Group>
      ) : (
        <p className={css.note} role="status">
          {text.none}
        </p>
      )}
      {data.partial && <p className={css.note}>{text.partial}</p>}
    </>
  );
}

function Row({
  found,
  projects,
  onSelect,
}: {
  found: Found;
  projects: Project[];
  onSelect: () => void;
}) {
  const [hit] = found.hits;
  const folder = found.project_path ?? found.folder;
  const where =
    projects.find(({ path }) => path === folder)?.name ??
    folder?.split("/").filter(Boolean).at(-1) ??
    text.unknownProject;
  const kind = found.kind === "codex" ? "codex" : "claude";
  return (
    <Command.Item
      className={css.row}
      value={`${FOUND}${found.kind} ${found.account_id} ${found.conversation_id}`}
      onSelect={onSelect}
    >
      <KindIcon of={{ kind }} />
      <span className={css.what}>
        <span className={css.head}>
          <span className={css.name}>{found.name ?? text.unnamed}</span>
          <span className={css.meta}>
            {[
              t.shell.session.kinds[kind],
              where,
              found.last_at_ms == null ? text.unknownDate : date(found.last_at_ms),
            ].join(", ")}
          </span>
        </span>
        {hit && (
          <span className={css.excerpt}>
            <span className="visually-hidden">
              {hit.speaker === "user" ? text.you : text.agent} :{" "}
            </span>
            {tail(hit.before)}
            <mark>{hit.matched}</mark>
            {hit.after}
          </span>
        )}
      </span>
    </Command.Item>
  );
}
