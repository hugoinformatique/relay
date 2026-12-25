import { useQuery } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import type { PhonePairing, Schemas } from "@/lib/api";
import { lasting } from "@/lib/format";
import { t } from "@/lib/text";
import { call, type Failure } from "@/lib/transport";
import { Button, CopyButton, Dialog, FailureNotice, Spinner } from "@/ui";
import { LOOKING, useGreetPhones } from "./phones";
import css from "./settings.module.css";

const text = t.shell.settings.phone;
/** Marge claire exigée autour d'un QR code, en modules. */
const QUIET = 4;

export function PhoneDialog({
  server,
  devices,
  open,
  attempt,
  known,
  onRenew,
  onClose,
}: {
  server: string;
  devices: Schemas["Device"][];
  open: boolean;
  /** Change à chaque demande d'un code neuf. */
  attempt: number;
  /** Appareils déjà autorisés à l'ouverture. */
  known: ReadonlySet<string>;
  onRenew: () => void;
  onClose: () => void;
}) {
  const arrived = devices.find((device) => !known.has(device.id));
  // Hors du préfixe du serveur : une resynchronisation ne doit pas remplacer le code affiché.
  const pairing = useQuery<PhonePairing, Failure>({
    queryKey: ["pair_phone", server, attempt],
    queryFn: () => call<PhonePairing>("pair_phone", { server }),
    enabled: open,
    gcTime: 0,
    retry: false,
  });
  useGreetPhones(server, LOOKING, open && !arrived && pairing.isSuccess);
  return (
    <Dialog
      open={open}
      onClose={onClose}
      title={arrived ? text.joined(arrived.name) : text.add}
      footer={
        <Button variant={arrived ? "primary" : "quiet"} onClick={onClose} autoFocus>
          {arrived ? text.done : t.common.close}
        </Button>
      }
    >
      {arrived ? null : pairing.data ? (
        <Code key={pairing.data.code} pairing={pairing.data} onRenew={onRenew} />
      ) : pairing.error ? (
        <FailureNotice
          failure={pairing.error}
          action={<Button onClick={onRenew}>{t.common.retry}</Button>}
        />
      ) : (
        <p role="status">
          <Spinner /> {text.preparing}
        </p>
      )}
    </Dialog>
  );
}

function Code({ pairing, onRenew }: { pairing: PhonePairing; onRenew: () => void }) {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, []);
  const left = pairing.expires_at_ms - now;
  if (left <= 0) {
    return (
      <div className={css.phone}>
        <p role="status">{text.expired}</p>
        <Button variant="primary" onClick={onRenew}>
          {text.renew}
        </Button>
      </div>
    );
  }
  const { size, path } = pairing.qr;
  const side = size + 2 * QUIET;
  return (
    <div className={css.phone}>
      <p>{text.near}</p>
      <svg
        className={css.qr}
        role="img"
        aria-label={text.qr}
        viewBox={`${-QUIET} ${-QUIET} ${side} ${side}`}
        shapeRendering="crispEdges"
      >
        <path d={path} />
      </svg>
      <p>{text.scan}</p>
      <div className={css.link}>
        <span>{text.other}</span>
        <CopyButton text={pairing.link} label={text.copy} />
      </div>
      <p className={css.quiet}>{text.remaining(lasting(left))}</p>
    </div>
  );
}
