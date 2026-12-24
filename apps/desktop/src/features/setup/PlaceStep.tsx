import { CaretRight, Cloud, Desktop, Question } from "@phosphor-icons/react";
import { t } from "@/lib/text";
import { Step } from "./Setup";
import css from "./setup.module.css";

const text = t.setup.place;
const PLACES = [
  { id: "vps", Icon: Cloud },
  { id: "own", Icon: Desktop },
  { id: "unsure", Icon: Question },
] as const;

export type Place = (typeof PLACES)[number]["id"];

/** Première question : où vivront les projets. Chaque réponse mène à un parcours différent. */
export function PlaceStep({ onPick }: { onPick: (place: Place) => void }) {
  return (
    <Step title={text.title} intro={text.intro}>
      <ul className={css.choices}>
        {PLACES.map(({ id, Icon }) => (
          <li key={id}>
            <button type="button" onClick={() => onPick(id)}>
              <Icon size={22} aria-hidden="true" />
              <span>
                <strong>{text[id].title}</strong>
                <small>{text[id].body}</small>
              </span>
              <CaretRight size={13} weight="bold" aria-hidden="true" />
            </button>
          </li>
        ))}
      </ul>
    </Step>
  );
}
