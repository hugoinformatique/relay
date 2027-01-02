import { ArrowUpRight } from "@/ui/directed";
import { useId, useState } from "react";
import type { Schemas } from "@/lib/api";
import { api, client, useAction } from "@/lib/server";
import { spoken } from "@/lib/language";
import { t } from "@/lib/text";
import { transport } from "@/lib/transport";
import { Button, Dialog, FailureNotice, Field, Segments, Select } from "@/ui";
import { VOICE, type VoiceStatus } from "./dictation";
import { languageName, LANGUAGES } from "./languages";
import css from "./voice.module.css";

const text = t.voice;
type Service = Schemas["VoiceService"];
type Voice = Schemas["Voice"];

const SERVICES = (["openai", "groq", "wispr", "own"] as const).map((value) => ({
  value,
  label: text.services[value],
}));

/** Pages où créer une clé. Wispr Flow n'en ouvre pas à tout le monde. */
const KEYS: Partial<Record<Service, string>> = {
  openai: "https://platform.openai.com/api-keys",
  groq: "https://console.groq.com/keys",
};

const remember = (server: string) => (status: VoiceStatus) =>
  void client.setQueryData([server, "voice", VOICE], status);

/** Choix du service qui transcrit. Il est essayé avant d'être enregistré. */
export function VoiceDialog({
  server,
  voice,
  open,
  onClose,
}: {
  server: string;
  voice: Voice | null;
  open: boolean;
  onClose: () => void;
}) {
  const form = useId();
  const save = useAction((body: Schemas["SetVoice"]) =>
    api<VoiceStatus>(server, "PUT", VOICE, body),
  );
  const forget = useAction(() => api<VoiceStatus>(server, "DELETE", VOICE));
  const close = () => {
    save.reset();
    forget.reset();
    onClose();
  };
  const done = (status: VoiceStatus) => {
    remember(server)(status);
    close();
  };
  return (
    <Dialog
      open={open}
      onClose={close}
      title={text.title}
      footer={
        <>
          {voice && (
            <Button
              variant="danger"
              busy={forget.isPending}
              onClick={() => forget.mutate(undefined, { onSuccess: done })}
            >
              {text.forget}
            </Button>
          )}
          <Button onClick={close}>{t.common.cancel}</Button>
          <Button type="submit" form={form} variant="primary" busy={save.isPending}>
            {save.isPending ? text.saving : text.save}
          </Button>
        </>
      }
    >
      <Form id={form} voice={voice} onSave={(body) => save.mutate(body, { onSuccess: done })} />
      {(save.error ?? forget.error) && <FailureNotice failure={(save.error ?? forget.error)!} />}
    </Dialog>
  );
}

function Form({
  id,
  voice,
  onSave,
}: {
  id: string;
  voice: Voice | null;
  onSave: (body: Schemas["SetVoice"]) => void;
}) {
  const [service, setService] = useState<Service>(voice?.service ?? "openai");
  const [url, setUrl] = useState(voice?.service === "own" ? voice.url : "");
  const [key, setKey] = useState("");
  const [model, setModel] = useState(voice?.service === "own" ? (voice.model ?? "") : "");
  const [language, setLanguage] = useState(voice ? (voice.language ?? "") : spoken());
  const own = service === "own";
  const kept = voice?.service === service && voice.has_key;
  const page = KEYS[service];
  return (
    <form
      id={id}
      className={css.form}
      noValidate
      onSubmit={(event) => {
        event.preventDefault();
        onSave({
          service,
          url: own ? url.trim() : null,
          key: key.trim() || null,
          model: own ? model.trim() || null : null,
          language: language || null,
        });
      }}
    >
      <Segments
        label={text.service}
        value={service}
        options={SERVICES}
        onChange={(next) => {
          setService(next);
          setKey("");
        }}
      />
      <p>{own ? text.local : text.remote}</p>
      {own && (
        <Field
          label={text.url}
          hint={text.urlHint}
          inputMode="url"
          latin
          placeholder="http://127.0.0.1:8080"
          value={url}
          onChange={(event) => setUrl(event.target.value)}
        />
      )}
      <div className={css.key}>
        <Field
          label={own ? text.keyOptional : text.key}
          hint={service === "wispr" ? text.keyHintWispr : text.keyHint}
          type="password"
          placeholder={kept ? text.keyKept : undefined}
          value={key}
          onChange={(event) => setKey(event.target.value)}
        />
        {page && !kept && (
          <Button onClick={() => void transport().then((app) => app.openUrl(page))}>
            {text.getKey(text.services[service])}
            <ArrowUpRight size={13} aria-hidden="true" />
          </Button>
        )}
      </div>
      <div className={own ? css.pair : undefined}>
        <Select label={text.language} value={language} onChange={setLanguage}>
          <option value="">{text.anyLanguage}</option>
          {LANGUAGES.concat(LANGUAGES.includes(language) || !language ? [] : [language]).map(
            (code) => (
              <option key={code} value={code}>
                {languageName(code)}
              </option>
            ),
          )}
        </Select>
        {own && (
          <Field
            label={text.model}
            hint={text.modelHint}
            value={model}
            onChange={(event) => setModel(event.target.value)}
          />
        )}
      </div>
    </form>
  );
}
