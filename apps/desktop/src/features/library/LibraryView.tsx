import { ArrowLeft, CaretRight } from "@phosphor-icons/react";
import { useState, type ReactNode } from "react";
import { Page, Section } from "@/app/Page";
import { context, Problems, toolName } from "@/features/config/shared";
import { plain, SkillList } from "@/features/config/SkillList";
import type { Schemas } from "@/lib/api";
import { api, useAction, useApi, useLink } from "@/lib/server";
import { t } from "@/lib/text";
import { Button, Dialog, Empty, FailureNotice, Field, Segments, Spinner } from "@/ui";
import css from "./library.module.css";
import { bankPath, GithubLink, refresh } from "./parts";
import { SkillSheet, type Target } from "./SkillSheet";
import { sourceOf } from "./source";

const text = t.library;
const THEMES = ["interface", "method", "quality", "services"] as const;
const SEARCH_ABOVE = 8;

type Installed = Schemas["InstalledSkill"];

/** Skills à découvrir sur GitHub, et celles que les agents ont déjà. */
export function LibraryView({ server }: { server: string }) {
  const [part, setPart] = useState<"discover" | "installed">("discover");
  const [source, setSource] = useState<string>();
  const [target, setTarget] = useState<Target>();
  const [done, setDone] = useState("");
  const library = useApi<Schemas["Library"]>(server, "library", "/v1/library");
  const offline = useLink(server).state === "offline";
  const open = (next: Target) => {
    setDone("");
    setTarget(next);
  };
  const sheet = target && (
    <SkillSheet
      server={server}
      target={target}
      installed={library.data?.installed.find(
        (item) => item.source === target.source && item.path === target.path,
      )}
      onClose={() => setTarget(undefined)}
      onDone={(name) => {
        setTarget(undefined);
        setDone(text.done(name));
      }}
    />
  );
  const status = (
    <p className={css.status} role="status">
      {done}
    </p>
  );

  if (source) {
    const bank = library.data?.banks.find((item) => item.source === source);
    return (
      <>
        <BankPage
          server={server}
          source={source}
          title={bank?.title ?? source}
          installed={library.data?.installed ?? []}
          status={status}
          onBack={() => setSource(undefined)}
          onOpen={open}
        />
        {sheet}
      </>
    );
  }
  return (
    <Page title={text.title}>
      <div className={css.body}>
        <Segments
          label={text.parts}
          value={part}
          onChange={(next) => {
            setDone("");
            setPart(next);
          }}
          options={[
            { value: "discover", label: text.discover },
            { value: "installed", label: text.installed },
          ]}
        />
        {status}
        {library.error && !offline && <FailureNotice failure={library.error} />}
        {!library.data && !library.error && (
          <p className={css.quiet} role="status">
            {offline ? (
              text.offline
            ) : (
              <>
                <Spinner /> {text.loading}
              </>
            )}
          </p>
        )}
        {library.data &&
          (part === "discover" ? (
            <Discover library={library.data} onBank={setSource} onOpen={open} />
          ) : (
            <Installed
              server={server}
              installed={library.data.installed}
              onOpen={open}
              onRemoved={(name) => setDone(text.removed(name))}
            />
          ))}
      </div>
      {sheet}
    </Page>
  );
}

function Discover({
  library,
  onBank,
  onOpen,
}: {
  library: Schemas["Library"];
  onBank: (source: string) => void;
  onOpen: (target: Target) => void;
}) {
  const [query, setQuery] = useState("");
  const source = sourceOf(query);
  const wanted = source ? "" : plain(query.trim());
  const matches = (...words: string[]) => plain(words.join(" ")).includes(wanted);
  const picks = library.picks.filter((pick) =>
    matches(pick.name, pick.summary, text.themes[pick.theme]),
  );
  const banks = library.banks.filter((bank) => matches(bank.title, bank.summary, bank.source));
  return (
    <>
      <p className={css.intro}>{text.intro}</p>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          if (source) onBank(source);
        }}
      >
        <Field
          label={text.search}
          type="search"
          value={query}
          onChange={(event) => setQuery(event.target.value)}
        />
      </form>
      {source ? (
        <ul className={css.list}>
          <Row title={text.open(source)} body={text.openHint} onClick={() => onBank(source)} />
        </ul>
      ) : (
        <>
          {picks.length === 0 && (
            <Empty
              title={text.noResult}
              action={<Button onClick={() => setQuery("")}>{text.clear}</Button>}
            >
              {text.noResultBody}
            </Empty>
          )}
          {THEMES.map((theme) => {
            const own = picks.filter((pick) => pick.theme === theme);
            return (
              own.length > 0 && (
                <Section key={theme} title={text.themes[theme]}>
                  <ul className={css.list}>
                    {own.map((pick) => (
                      <Row
                        key={`${pick.source} ${pick.path}`}
                        title={pick.name}
                        body={pick.summary}
                        has={has(library.installed, pick)}
                        onClick={() => onOpen(pick)}
                      />
                    ))}
                  </ul>
                </Section>
              )
            );
          })}
          {(banks.length > 0 || picks.length === 0) && (
            <Section title={text.banks}>
              <ul className={css.list}>
                {(banks.length > 0 ? banks : library.banks).map((bank) => (
                  <Row
                    key={bank.source}
                    title={bank.title}
                    body={bank.summary}
                    onClick={() => onBank(bank.source)}
                  />
                ))}
              </ul>
            </Section>
          )}
        </>
      )}
    </>
  );
}

const has = (installed: Installed[], skill: { source: string; path: string }) =>
  installed.some((item) => item.source === skill.source && item.path === skill.path);

function Row({
  title,
  body,
  has = false,
  onClick,
}: {
  title: string;
  body: string;
  has?: boolean;
  onClick: () => void;
}) {
  return (
    <li>
      <button type="button" className={css.row} onClick={onClick}>
        <span className={css.main}>
          <strong>{title}</strong>
          <span>{body}</span>
        </span>
        {has && <span className={css.has}>{text.has}</span>}
        <CaretRight size={12} weight="bold" aria-hidden="true" />
      </button>
    </li>
  );
}

function BankPage({
  server,
  source,
  title,
  installed,
  status,
  onBack,
  onOpen,
}: {
  server: string;
  source: string;
  title: string;
  installed: Installed[];
  status: ReactNode;
  onBack: () => void;
  onOpen: (target: Target) => void;
}) {
  const [query, setQuery] = useState("");
  const bank = useApi<Schemas["BankContent"]>(server, "library", bankPath(source));
  const offline = useLink(server).state === "offline";
  const all = bank.data?.skills ?? [];
  const shown = all.filter((skill) =>
    plain(`${skill.name} ${skill.description ?? ""}`).includes(plain(query.trim())),
  );
  return (
    <Page title={title}>
      <div className={css.body}>
        <div className={css.tools}>
          <Button onClick={onBack}>
            <ArrowLeft size={14} aria-hidden="true" />
            {text.back}
          </Button>
          <GithubLink path={source} />
        </div>
        {status}
        {bank.error && !offline && (
          <FailureNotice
            failure={bank.error}
            action={
              <Button busy={bank.isFetching} onClick={() => void bank.refetch()}>
                {t.common.retry}
              </Button>
            }
          />
        )}
        {!bank.data && !bank.error && (
          <p className={css.quiet} role="status">
            {offline ? (
              text.offline
            ) : (
              <>
                <Spinner /> {text.reading(source)}
              </>
            )}
          </p>
        )}
        {all.length > SEARCH_ABOVE && (
          <Field
            label={text.searchBank}
            type="search"
            value={query}
            onChange={(event) => setQuery(event.target.value)}
          />
        )}
        {bank.data &&
          (shown.length === 0 ? (
            <Empty
              title={text.noneInBank}
              action={<Button onClick={() => setQuery("")}>{text.clear}</Button>}
            />
          ) : (
            <Section title={text.count(shown.length)}>
              <ul className={css.list}>
                {shown.map((skill) => (
                  <Row
                    key={skill.path}
                    title={skill.name}
                    body={skill.description ?? text.noDescription}
                    has={has(installed, { source, path: skill.path })}
                    onClick={() => onOpen({ source, path: skill.path, name: skill.name })}
                  />
                ))}
              </ul>
            </Section>
          ))}
        {bank.data?.truncated && <p className={css.quiet}>{text.truncated}</p>}
      </div>
    </Page>
  );
}

function Installed({
  server,
  installed,
  onOpen,
  onRemoved,
}: {
  server: string;
  installed: Installed[];
  onOpen: (target: Target) => void;
  onRemoved: (name: string) => void;
}) {
  const [leaving, setLeaving] = useState<Installed>();
  const accounts = useApi<Schemas["Accounts"]>(server, "accounts", "/v1/accounts");
  // Aucun événement ne signale un fichier modifié sur le serveur : on relit de temps en temps.
  const skills = useApi<Schemas["Skills"]>(server, "config", "/v1/config/skills", {
    refetchInterval: 30_000,
  });
  const ctx = context(accounts.data?.accounts);
  const remove = useAction(async ({ skill, force }: { skill: Installed; force: boolean }) => {
    await api(server, "DELETE", `/v1/library/installed/${skill.id}?force=${force}`).finally(() =>
      refresh(server),
    );
    setLeaving(undefined);
    onRemoved(skill.name);
  });
  const folders = installed.flatMap((skill) => skill.folders);
  const others = skills.data?.skills.filter(
    (skill) => !folders.some((folder) => skill.path.startsWith(`${folder}/`)),
  );
  return (
    <>
      {remove.error && <FailureNotice failure={remove.error} />}
      <Section title={text.yours}>
        {installed.length === 0 ? (
          <Empty title={text.noneYours}>{text.noneYoursBody}</Empty>
        ) : (
          <ul className={css.list}>
            {installed.map((skill) => (
              <li key={skill.id} className={css.owned}>
                <span className={css.main}>
                  <strong>{skill.name}</strong>
                  <span>
                    {text.from(
                      skill.source,
                      skill.tools.length > 1 ? text.both : skill.tools.map(toolName).join(""),
                    )}
                  </span>
                </span>
                <Button onClick={() => onOpen(skill)}>{text.see}</Button>
                <Button
                  busy={remove.isPending && remove.variables.skill.id === skill.id}
                  onClick={() =>
                    skill.modified ? setLeaving(skill) : remove.mutate({ skill, force: false })
                  }
                >
                  {text.remove}
                </Button>
              </li>
            ))}
          </ul>
        )}
      </Section>
      {skills.error && <FailureNotice failure={skills.error} />}
      {skills.data && others && (
        <Section title={text.others}>
          <Problems problems={skills.data.problems} short={ctx.short} />
          <SkillList skills={others} ctx={ctx} />
        </Section>
      )}
      {leaving && (
        <Dialog
          open
          title={text.removeEdited(leaving.name)}
          onClose={() => setLeaving(undefined)}
          footer={
            <>
              <Button onClick={() => setLeaving(undefined)}>{t.common.cancel}</Button>
              <Button
                variant="danger"
                busy={remove.isPending}
                onClick={() => remove.mutate({ skill: leaving, force: true })}
              >
                {text.remove}
              </Button>
            </>
          }
        >
          <p>{text.removeEditedBody}</p>
        </Dialog>
      )}
    </>
  );
}
