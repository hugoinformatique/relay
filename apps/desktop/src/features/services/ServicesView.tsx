import { ArrowSquareOut } from "@phosphor-icons/react";
import { Page, Section } from "@/app/Page";
import { Logo } from "@/features/tools/icons";
import type { Service, ServiceIncident } from "@/lib/api";
import { when } from "@/lib/format";
import { useAction, useLink } from "@/lib/server";
import { t } from "@/lib/text";
import { transport } from "@/lib/transport";
import { Button, Disclosure, FailureNotice, Spinner } from "@/ui";
import { failing, near, stateOf, troubled, useServices } from "./services";
import css from "./services.module.css";

const text = t.services;

/** Ce que les fournisseurs annoncent sur leurs pages de statut, pour les outils de ce serveur. */
export function ServicesView({ server }: { server: string }) {
  const { data, error, refresh } = useServices(server);
  const again = useAction(refresh);
  const offline = useLink(server).state === "offline";
  const upset = data?.filter(troubled) ?? [];
  const calm = data?.filter((service) => !troubled(service) && service.readable) ?? [];
  const apart = data?.filter(({ readable }) => !readable) ?? [];
  const read = data?.flatMap(({ read_at_ms }) => read_at_ms ?? []);
  return (
    <Page
      title={text.title}
      actions={
        data && (
          <div className={css.actions}>
            {read && read.length > 0 && <span>{text.readAt(when(Math.min(...read)))}</span>}
            <Button busy={again.isPending} onClick={() => again.mutate(undefined)}>
              {text.refresh}
            </Button>
          </div>
        )
      }
    >
      {(error ?? again.error) && <FailureNotice failure={(error ?? again.error)!} />}
      {!data && !error && (
        <p className={css.wait} role="status">
          {offline ? (
            text.offline
          ) : (
            <>
              <Spinner /> {text.loading}
            </>
          )}
        </p>
      )}
      {data && (
        <>
          <Verdict services={data} />
          {upset.length > 0 && (
            <ul className={css.upset}>
              {upset.map((service) => (
                <Upset key={service.id} service={service} />
              ))}
            </ul>
          )}
          {calm.length > 0 && (
            <Section title={upset.length > 0 ? text.others : text.yours}>
              <ul className={css.list}>
                {calm.map((service) => (
                  <Calm key={service.id} service={service} />
                ))}
              </ul>
            </Section>
          )}
          {apart.length > 0 && (
            <Section title={text.apart}>
              <p className={css.quiet}>{text.apartBody}</p>
              <ul className={css.list}>
                {apart.map((service) => (
                  <Calm key={service.id} service={service} />
                ))}
              </ul>
            </Section>
          )}
        </>
      )}
    </Page>
  );
}

/** La réponse à « est-ce que ça vient d'eux ? ». */
function Verdict({ services }: { services: Service[] }) {
  const down = services.filter(failing);
  const known = services.filter(({ level }) => level !== null);
  const silent = services.filter(({ readable, level }) => readable && level === null);
  const vendors = [...new Set(down.map(({ vendor }) => vendor))];
  const [title, body] =
    vendors.length > 0
      ? [text.verdict.failing(vendors), text.verdict.failingBody]
      : known.length === 0
        ? [text.verdict.unknown, text.verdict.unknownBody]
        : silent.length > 0
          ? [text.verdict.partial(silent.map(({ name }) => name)), text.verdict.partialBody]
          : services.some(troubled)
            ? [text.verdict.watch, text.verdict.watchBody]
            : [text.verdict.calm, text.verdict.calmBody];
  return (
    <div className={css.verdict} role="status">
      <h2>{title}</h2>
      <p>{body}</p>
    </div>
  );
}

function Upset({ service }: { service: Service }) {
  const incidents = near(service);
  const elsewhere = service.incidents.length - incidents.length;
  return (
    <li data-tone={failing(service) ? "warn" : undefined}>
      <div className={css.head}>
        <Logo id={service.id} size={22} />
        <div className={css.name}>
          <h3>{service.name}</h3>
          <span>{stateOf(service)}</span>
        </div>
        <PageLink service={service} />
      </div>
      {incidents.map((incident) => (
        <Incident key={incident.name} incident={incident} vendor={service.vendor} />
      ))}
      {incidents.length === 0 && <p>{text.noDetail(service.vendor)}</p>}
      {elsewhere > 0 && <p className={css.quiet}>{text.elsewhere(elsewhere, service.vendor)}</p>}
    </li>
  );
}

function Incident({ incident, vendor }: { incident: ServiceIncident; vendor: string }) {
  const started = Date.parse(incident.started_at ?? "");
  const updated = Date.parse(incident.updated_at ?? "");
  return (
    <div className={css.incident}>
      {/* Le titre et le message sont ceux du fournisseur, presque toujours en anglais. */}
      <h4 lang="en">{incident.name}</h4>
      <p>
        {[
          text.phases[incident.phase],
          !Number.isNaN(started) && text.since(when(started)),
          incident.direct === null && text.uncertain(vendor),
        ]
          .filter(Boolean)
          .join(" ")}
      </p>
      {incident.message && (
        <blockquote>
          <p lang="en">{incident.message}</p>
          <footer>{text.said(vendor, Number.isNaN(updated) ? undefined : when(updated))}</footer>
        </blockquote>
      )}
    </div>
  );
}

function Calm({ service }: { service: Service }) {
  const elsewhere = service.incidents.length;
  return (
    <li>
      <div className={css.head}>
        <Logo id={service.id} size={18} />
        <div className={css.name}>
          <strong>{service.name}</strong>
          {service.vendor !== service.name && <small>{service.vendor}</small>}
        </div>
        {service.readable && (
          <span className={css.state} data-unknown={service.level === null || undefined}>
            {stateOf(service)}
          </span>
        )}
        {service.page ? <PageLink service={service} /> : <span>{text.noPage}</span>}
      </div>
      {elsewhere > 0 && (
        <Disclosure label={text.elsewhere(elsewhere, service.vendor)}>
          {service.incidents.map((incident) => (
            <Incident key={incident.name} incident={incident} vendor={service.vendor} />
          ))}
        </Disclosure>
      )}
    </li>
  );
}

function PageLink({ service }: { service: Service }) {
  const { page } = service;
  if (!page) return null;
  return (
    <Button
      variant="plain"
      aria-label={text.openPage(service.name)}
      onClick={() => void transport().then((app) => app.openUrl(page))}
    >
      {text.page}
      <ArrowSquareOut size={14} aria-hidden="true" />
    </Button>
  );
}
