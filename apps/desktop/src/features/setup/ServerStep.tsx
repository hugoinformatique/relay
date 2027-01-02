import { useMutation } from "@tanstack/react-query";
import { useRef, useState, type FormEvent } from "react";
import type { Credential, Facts, Probe, Server, Target } from "@/lib/api";
import { t } from "@/lib/text";
import { call, transport, type Failure } from "@/lib/transport";
import { Button, Disclosure, FailureNotice, Field, Segments } from "@/ui";
import type { Reach } from "./MachineStep";
import { Step } from "./Setup";
import css from "./setup.module.css";

const text = t.setup.server;
const EXAMPLES = { vps: "203.0.113.10", local: "192.168.1.20", tailscale: "100.64.0.10" };

/** Accepte `utilisateur@adresse:port`, collé tel quel depuis la fiche d'un hébergeur. */
export function parseAddress(input: string): { host: string; user?: string; port?: string } {
  // Les hébergeurs donnent souvent la commande entière : « ssh -p 2222 root@203.0.113.7 ».
  const option = /(?:^|\s)-p\s*(\d+)(?=\s|$)/.exec(input);
  const address = input.replace(option?.[0] ?? "", " ").trim();
  const match = /^(?:ssh\s+)?(?:([^@\s]+)@)?(\[[^\]]+\]|[^:\s]+|[0-9a-f:]+)(?::(\d+))?$/i.exec(
    address,
  );
  if (!match?.[2]) return { host: input.trim() };
  return {
    host: match[2].replace(/^\[|\]$/g, ""),
    user: match[1],
    port: match[3] ?? option?.[1],
  };
}

export interface LoggedIn {
  server: Server;
  facts: Facts;
}

export function ServerStep({
  reach,
  onLogin,
  onBack,
}: {
  /** D'où vient l'adresse demandée. */
  reach: "vps" | Reach;
  onLogin: (found: LoggedIn) => Promise<void>;
  onBack: () => void;
}) {
  const [host, setHost] = useState("");
  const [user, setUser] = useState("");
  const [port, setPort] = useState("22");
  const [tried, setTried] = useState(false);
  const form = useRef<HTMLFormElement>(null);
  const probe = useMutation<Probe, Failure, Target>({
    mutationFn: (target) => call<Probe>("ssh_probe", target),
  });
  const target: Target = { host, user: user.trim(), port: Number(port) };
  const errors = {
    host: host ? null : text.hostMissing,
    user: target.user ? null : text.userMissing,
    port: target.port >= 1 && target.port <= 65535 ? null : text.portInvalid,
  };

  if (probe.data) {
    return (
      <Login target={target} probe={probe.data} onBack={() => probe.reset()} onLogin={onLogin} />
    );
  }

  const spread = (value: string) => {
    const parsed = parseAddress(value);
    setHost(parsed.host);
    if (parsed.user) setUser(parsed.user);
    if (parsed.port) setPort(parsed.port);
  };
  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (probe.isPending) return;
    setTried(true);
    const wrong = (["host", "user", "port"] as const).find((name) => errors[name]);
    if (wrong) form.current?.querySelector<HTMLInputElement>(`[name=${wrong}]`)?.focus();
    else probe.mutate(target);
  };

  return (
    <Step title={text.title} intro={text.intro}>
      <form ref={form} className={css.form} onSubmit={submit} noValidate>
        <div className={css.address}>
          <Field
            name="host"
            label={text.host}
            latin
            placeholder={EXAMPLES[reach]}
            hint={text.hints[reach]}
            value={host}
            autoFocus
            error={tried ? errors.host : null}
            onChange={(event) => setHost(event.target.value)}
            onBlur={(event) => spread(event.target.value)}
          />
          <Field
            name="port"
            label={text.port}
            latin
            inputMode="numeric"
            value={port}
            error={tried ? errors.port : null}
            onChange={(event) => setPort(event.target.value.replace(/\D/g, ""))}
          />
          <Field
            name="user"
            className={css.wide}
            label={text.user}
            latin
            placeholder="ubuntu"
            value={user}
            error={tried ? errors.user : null}
            onChange={(event) => setUser(event.target.value)}
          />
        </div>
        {probe.error && <FailureNotice failure={probe.error} />}
        <div className={css.actions}>
          <Button variant="primary" size="large" type="submit" busy={probe.isPending}>
            {text.connect}
          </Button>
          <Button variant="plain" size="large" onClick={onBack} disabled={probe.isPending}>
            {t.common.back}
          </Button>
        </div>
      </form>
    </Step>
  );
}

function Login({
  target,
  probe,
  onBack,
  onLogin,
}: {
  target: Target;
  probe: Probe;
  onBack: () => void;
  onLogin: (found: LoggedIn) => Promise<void>;
}) {
  const text = t.setup.login;
  const [method, setMethod] = useState<"password" | "key">(probe.password ? "password" : "key");
  const [password, setPassword] = useState("");
  const [file, setFile] = useState<string | null>(null);
  const [passphrase, setPassphrase] = useState("");
  const [missing, setMissing] = useState(false);
  const field = useRef<HTMLInputElement>(null);
  const login = useMutation<void, Failure, Credential>({
    mutationFn: async (credential) => {
      const found = await call<LoggedIn>("ssh_login", {
        target,
        fingerprint: probe.fingerprint,
        credential,
      });
      setPassword("");
      setPassphrase("");
      await onLogin(found);
    },
    // Sinon le cache garderait le mot de passe plusieurs minutes.
    gcTime: 0,
  });
  const locked = login.error?.code.startsWith("key_passphrase") ?? false;
  const asksPassphrase = method === "key" && file !== null && (locked || passphrase !== "");

  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (login.isPending) return;
    if (probe.open) login.mutate({ kind: "automatic" });
    else if (method === "password") {
      setMissing(!password);
      if (password) login.mutate({ kind: "password", password });
      else field.current?.focus();
    } else if (file) login.mutate({ kind: "key_file", path: file, passphrase: passphrase || null });
    else login.mutate({ kind: "automatic" });
  };

  return (
    <Step title={text.title(target.host)}>
      <form className={css.form} onSubmit={submit} noValidate>
        <dl className={css.identity}>
          <dt>{text.fingerprint}</dt>
          <dd>
            <code>{probe.fingerprint}</code>
            <p>{probe.known ? text.knownHost : text.newHost}</p>
          </dd>
        </dl>
        {probe.open ? (
          <p className={css.note}>{text.open}</p>
        ) : (
          <>
            {probe.password && probe.key && (
              <div>
                <Segments
                  label={text.method}
                  value={method}
                  options={[
                    { value: "password", label: text.password },
                    { value: "key", label: text.key },
                  ]}
                  onChange={(next) => {
                    login.reset();
                    setMethod(next);
                  }}
                />
              </div>
            )}
            {method === "password" ? (
              <Field
                ref={field}
                type="password"
                label={text.password}
                hint={text.passwordHint}
                value={password}
                autoFocus
                error={missing && !password ? text.passwordMissing : null}
                onChange={(event) => setPassword(event.target.value)}
              />
            ) : (
              <div className={css.key}>
                {file ? <code>{file}</code> : <p className={css.note}>{text.keyAutomatic}</p>}
                <Button
                  onClick={() => {
                    if (file) {
                      setFile(null);
                      login.reset();
                      return;
                    }
                    void transport()
                      .then((app) => app.pickFile(text.keyFileTitle))
                      .then((path) => {
                        login.reset();
                        setPassphrase("");
                        setFile(path);
                      });
                  }}
                >
                  {file ? text.keyAutomaticAgain : text.keyFile}
                </Button>
              </div>
            )}
            {asksPassphrase && (
              <Field
                type="password"
                label={text.passphrase}
                value={passphrase}
                autoFocus
                onChange={(event) => setPassphrase(event.target.value)}
              />
            )}
            <Disclosure label={text.whatChanges}>
              <div className={css.detail}>
                <p>{text.keyLine}</p>
                <pre className={css.lines}>ssh-ed25519 AAAA… merja-app:…</pre>
              </div>
            </Disclosure>
          </>
        )}
        {login.error && login.error.code !== "key_passphrase_needed" && (
          <FailureNotice failure={login.error} />
        )}
        <div className={css.actions}>
          <Button variant="primary" size="large" type="submit" busy={login.isPending}>
            {text.submit}
          </Button>
          <Button variant="plain" size="large" onClick={onBack} disabled={login.isPending}>
            {t.setup.server.change}
          </Button>
        </div>
      </form>
    </Step>
  );
}
