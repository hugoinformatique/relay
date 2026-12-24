import { ArrowSquareOut } from "@phosphor-icons/react";
import { useQuery } from "@tanstack/react-query";
import { Fragment, useId, useState } from "react";
import type { Offer, Offers } from "@/lib/api";
import { date, euros } from "@/lib/format";
import { t } from "@/lib/text";
import { call, transport, type Failure } from "@/lib/transport";
import { Button, Disclosure, FailureNotice, Notice, Segments, Spinner } from "@/ui";
import { Step } from "./Setup";
import css from "./setup.module.css";
import { CORES, sizeOf, SIZES, understand, type Plan, type Size } from "./sizing";

const text = t.setup.choose;
const SHOWN = 3;

/** Aide à choisir un VPS : quelques questions, une taille, puis des offres réelles. */
export function ChooseStep({ onBought, onBack }: { onBought: () => void; onBack: () => void }) {
  const [words, setWords] = useState("");
  const [chosen, setChosen] = useState<Partial<Plan>>({});
  const [size, setSize] = useState<Size>();
  const { gpu, ...guessed } = understand(words);
  // Un choix fait à la main l'emporte sur ce que le texte laisse deviner.
  const plan: Plan = { projects: "one", database: false, browser: false, ...guessed, ...chosen };

  if (size) {
    return (
      <Advice
        size={size}
        plan={plan}
        onSize={setSize}
        onBought={onBought}
        onBack={() => setSize(undefined)}
      />
    );
  }
  return (
    <Step title={text.title}>
      <form
        className={css.form}
        onSubmit={(event) => {
          event.preventDefault();
          setSize(sizeOf(plan));
        }}
      >
        <Words value={words} onChange={setWords} />
        {gpu && (
          <Notice tone="warn" title={text.gpu}>
            {text.gpuBody}
          </Notice>
        )}
        <div className={css.ask}>
          <p aria-hidden="true">{text.projects}</p>
          <Segments
            label={text.projects}
            value={plan.projects}
            onChange={(projects) => setChosen({ ...chosen, projects })}
            options={(["one", "few", "many"] as const).map((value) => ({
              value,
              label: text.count[value],
            }))}
          />
        </div>
        <fieldset className={css.needs}>
          <legend>{text.needs}</legend>
          {(["database", "browser"] as const).map((need) => (
            <label key={need}>
              <input
                type="checkbox"
                checked={plan[need]}
                onChange={(event) => setChosen({ ...chosen, [need]: event.target.checked })}
              />
              {text.need[need]}
            </label>
          ))}
        </fieldset>
        <div className={css.actions}>
          <Button variant="primary" size="large" type="submit">
            {text.advise}
          </Button>
          <Button variant="plain" size="large" onClick={onBack}>
            {t.common.back}
          </Button>
        </div>
      </form>
    </Step>
  );
}

function Words({ value, onChange }: { value: string; onChange: (value: string) => void }) {
  const id = useId();
  return (
    <div className={css.words}>
      <label htmlFor={id}>{text.describe}</label>
      <textarea
        id={id}
        rows={3}
        maxLength={600}
        placeholder={text.example}
        value={value}
        onChange={(event) => onChange(event.target.value)}
      />
    </div>
  );
}

function Advice({
  size,
  plan,
  onSize,
  onBought,
  onBack,
}: {
  size: Size;
  plan: Plan;
  onSize: (size: Size) => void;
  onBought: () => void;
  onBack: () => void;
}) {
  const [all, setAll] = useState(false);
  const offers = useQuery<Offers, Failure>({
    queryKey: ["offers", size],
    queryFn: () => call<Offers>("offers", { ram_gb: size }),
    staleTime: 10 * 60_000,
  });
  const list = offers.data?.offers ?? [];
  const shown = all ? list : list.slice(0, SHOWN);
  const paid = list.some((offer) => offer.paid_link);
  return (
    <Step title={text.size(size)} intro={text.because(CORES[size], plan)}>
      <div className={css.ask}>
        <p aria-hidden="true">{text.memory}</p>
        <Segments
          label={text.memory}
          value={`${size}`}
          onChange={(value) => onSize(Number(value) as Size)}
          options={SIZES.map((value) => ({ value: `${value}`, label: text.gigabytes(value) }))}
        />
      </div>
      <div>
        <Disclosure label={text.how}>
          <p className={css.detail}>{text.howBody}</p>
        </Disclosure>
      </div>
      {offers.isPending && (
        <p className={css.waiting} role="status">
          <Spinner /> {text.reading}
        </p>
      )}
      {offers.error && (
        <FailureNotice
          failure={offers.error}
          action={
            <Button busy={offers.isFetching} onClick={() => void offers.refetch()}>
              {t.common.retry}
            </Button>
          }
        />
      )}
      {offers.data && (
        <section className={css.offers}>
          <h2>{text.offers}</h2>
          {/* Avant les offres : le critère, ses limites et la rémunération éventuelle. */}
          <p className={css.note}>
            {text.ranking(list.length)} {paid ? text.paid : text.unpaid}
          </p>
          <ul>
            {shown.map((offer) => (
              <OfferRow key={`${offer.provider} ${offer.plan}`} offer={offer} cores={CORES[size]} />
            ))}
          </ul>
          {list.length > SHOWN && (
            <Button onClick={() => setAll(!all)}>
              {all ? text.fewer : text.more(list.length - SHOWN)}
            </Button>
          )}
        </section>
      )}
      <Notice title={text.order}>{text.orderBody}</Notice>
      <div className={css.actions}>
        <Button variant="primary" size="large" onClick={onBought}>
          {text.bought}
        </Button>
        <Button variant="plain" size="large" onClick={onBack}>
          {text.change}
        </Button>
      </div>
    </Step>
  );
}

function OfferRow({ offer, cores }: { offer: Offer; cores: number }) {
  const terms = [
    offer.commitment_months > 0 ? text.commitment(offer.commitment_months) : text.free,
    offer.setup_cents == null
      ? text.setupUnknown
      : offer.setup_cents > 0 && text.setup(euros(offer.setup_cents)),
  ].filter((term) => typeof term === "string");
  return (
    <li>
      <button type="button" onClick={() => void transport().then((app) => app.openUrl(offer.url))}>
        <span>
          <strong>
            {offer.provider} {offer.plan}
          </strong>
          <Facts of={text.specs(offer, cores)} />
          <small data-stock={offer.stock}>
            {text.stock[offer.stock]}
            {offer.stock === "available" && offer.regions.length > 0 ? text.at(offer.regions) : ""}
          </small>
        </span>
        <span>
          <strong>{price(offer)}</strong>
          {offer.monthly_cents != null && <Facts of={terms} />}
          {offer.monthly_cents != null && offer.price_read_at_ms != null && (
            <small>{text.readAt(date(offer.price_read_at_ms))}</small>
          )}
          {offer.paid_link && <small>{text.paidLink}</small>}
        </span>
        <ArrowSquareOut size={14} aria-hidden="true" />
      </button>
    </li>
  );
}

/** Le prix payé ensuite se lit au même rang que la promotion. */
function price({ monthly_cents: first, renewal_cents: then }: Offer): string {
  if (first == null) return text.noPrice;
  return then == null ? text.monthly(euros(first)) : text.promotion(euros(first), euros(then));
}

/** Des faits à la suite, qui ne se coupent qu'aux virgules. */
function Facts({ of }: { of: string[] }) {
  return (
    <small>
      {of.map((fact, index) => (
        <Fragment key={fact}>
          <span className={css.fact}>
            {fact}
            {index < of.length - 1 && ","}
          </span>{" "}
        </Fragment>
      ))}
    </small>
  );
}
