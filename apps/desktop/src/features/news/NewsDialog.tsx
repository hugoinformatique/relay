import { useRef, useState, type KeyboardEvent } from "react";
import { t } from "@/lib/text";
import { Button, Dialog, Disclosure } from "@/ui";
import css from "./news.module.css";
import { older, RELEASES, type Item, type News, type Release } from "./notes";
import { destination, type Places } from "./open";

const text = t.news;

const day = new Intl.DateTimeFormat("fr-FR", {
  day: "numeric",
  month: "long",
  year: "numeric",
  timeZone: "UTC",
});

interface Props {
  news: News;
  /** Absent avant l'installation : rien à essayer d'une version pas encore là. */
  places?: Places | undefined;
  onClose: () => void;
}

/** « Quoi de neuf » : la version en entier, les précédentes repliées. */
export function NewsDialog({ news, places, onClose }: Props) {
  const { latest, skipped } = news;
  const [all, setAll] = useState(false);
  const done = useRef<HTMLButtonElement>(null);
  const previous = older(latest.version, RELEASES);
  const shown = all ? previous : skipped;
  const tried = places && {
    ...places,
    open: (name: string | undefined) => {
      const go = destination(name);
      return (
        go &&
        (() => {
          onClose();
          go(places);
        })
      );
    },
  };
  // Entrée ferme, sauf sur une commande qui en fait déjà quelque chose.
  const enter = (event: KeyboardEvent) => {
    if (event.key !== "Enter" || (event.target as Element).closest("button, summary")) return;
    event.preventDefault();
    onClose();
  };
  return (
    <Dialog
      open
      onClose={onClose}
      className={css.news}
      initialFocus={done}
      onKeyDown={enter}
      title={
        <span className={css.head}>
          {text.heading}
          <small>{text.version(latest.version, day.format(new Date(latest.date)))}</small>
        </span>
      }
      footer={
        <>
          {previous.length > 0 && !all && (
            <Button variant="plain" className={css.all} onClick={() => setAll(true)}>
              {text.all}
            </Button>
          )}
          <Button variant="primary" ref={done} onClick={onClose}>
            {text.done}
          </Button>
        </>
      }
    >
      <Notes release={latest} open={tried?.open} />
      {shown.map((release) =>
        all ? (
          <section key={release.version} className={css.earlier}>
            <h3>{text.earlier(release.version)}</h3>
            <Notes release={release} />
          </section>
        ) : (
          <Disclosure key={release.version} label={text.earlier(release.version)}>
            <Notes release={release} />
          </Disclosure>
        ),
      )}
    </Dialog>
  );
}

type Open = (name: string | undefined) => (() => void) | undefined;

function Notes({ release, open }: { release: Release; open?: Open | undefined }) {
  const here = release.items.filter(({ on }) => on.includes("mac"));
  const phone = release.items.filter(({ on }) => !on.includes("mac"));
  const fresh = here.filter(({ kind }) => kind === "new");
  return (
    <div className={css.notes}>
      <p className={css.summary}>{release.title}</p>
      {fresh.length > 0 && (
        <ul className={css.fresh}>
          {fresh.map((item) => {
            const go = open?.(item.open);
            return (
              <li key={item.title}>
                <div>
                  <strong>{item.title}</strong>
                  <p>{item.body}</p>
                </div>
                {go && (
                  <Button variant="plain" aria-label={text.tryLabel(item.title)} onClick={go}>
                    {text.try}
                  </Button>
                )}
              </li>
            );
          })}
        </ul>
      )}
      {(["better", "fixed", "security"] as const).map((kind) => (
        <Group
          key={kind}
          title={text.kinds[kind]}
          items={here.filter((item) => item.kind === kind)}
        />
      ))}
      <Group title={text.phone} items={phone} quiet />
    </div>
  );
}

function Group({ title, items, quiet }: { title: string; items: Item[]; quiet?: boolean }) {
  if (!items.length) return null;
  return (
    <section className={css.group} data-quiet={quiet ? true : undefined}>
      <h4>{title}</h4>
      <ul>
        {items.map((item) => (
          <li key={item.title}>
            <strong>{item.title}</strong> <span>{item.body}</span>
          </li>
        ))}
      </ul>
    </section>
  );
}
