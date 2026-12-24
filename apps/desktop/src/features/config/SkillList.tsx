import { CaretRight } from "@phosphor-icons/react";
import { useState } from "react";
import type { Schemas } from "@/lib/api";
import { t } from "@/lib/text";
import { Button, Empty, Field } from "@/ui";
import css from "./config.module.css";
import { origin, type Context } from "./shared";

const text = t.config;
const SEARCH_ABOVE = 12;

/** Sans accents ni casse : « reservation » trouve « Réservation ». */
export const plain = (value: string) =>
  value
    .normalize("NFD")
    .replace(/\p{Diacritic}/gu, "")
    .toLowerCase();

export function SkillList({ skills, ctx }: { skills: Schemas["Skill"][]; ctx: Context }) {
  const [query, setQuery] = useState("");
  if (!skills.length) return <Empty title={text.noSkills}>{text.noSkillsBody}</Empty>;
  const searching = skills.length > SEARCH_ABOVE;
  const wanted = searching ? plain(query.trim()) : "";
  const shown = skills.filter((skill) =>
    plain(`${skill.name} ${skill.description ?? ""}`).includes(wanted),
  );
  return (
    <>
      {searching && (
        <Field
          label={text.search}
          type="search"
          value={query}
          onChange={(event) => setQuery(event.target.value)}
        />
      )}
      {shown.length === 0 ? (
        <Empty
          title={text.noResult}
          action={<Button onClick={() => setQuery("")}>{text.clearSearch}</Button>}
        >
          {text.noResultBody(query.trim())}
        </Empty>
      ) : (
        <ul className={css.list}>
          {shown.map((skill) => (
            <li key={[skill.tool, skill.path, skill.account_id, skill.project_path].join(" ")}>
              <details className={css.row}>
                <summary>
                  <CaretRight className={css.caret} size={11} weight="bold" aria-hidden="true" />
                  <span className={css.main}>
                    <strong>{skill.name}</strong>
                    <span className={css.description}>
                      {skill.description ?? text.noDescription}
                    </span>
                  </span>
                  <span className={css.aside}>
                    <span>{origin(skill, ctx)}</span>
                  </span>
                </summary>
                <dl className={css.detail}>
                  <dt>{text.detail.path}</dt>
                  <dd className={css.path} data-selectable>
                    {ctx.short(skill.path)}
                  </dd>
                </dl>
              </details>
            </li>
          ))}
        </ul>
      )}
    </>
  );
}
