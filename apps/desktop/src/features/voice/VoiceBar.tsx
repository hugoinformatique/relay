import { Check, X } from "@phosphor-icons/react";
import { useEffect, useRef, useState } from "react";
import { t } from "@/lib/text";
import { IconButton, Spinner } from "@/ui";
import type { Dictation } from "./dictation";
import type { Recording } from "./recorder";
import css from "./voice.module.css";

const text = t.voice;
const STEP_MS = 60;
const BAR = 3;
const GAP = 3;
/** Au-delà de ce silence, mieux vaut le dire que laisser parler dans le vide. */
const SILENT_MS = 4000;

const clock = (ms: number) => {
  const seconds = Math.floor(ms / 1000);
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;
};

/** L'onde de la vraie voix, la plus récente à droite. Plate, elle dit que le micro n'entend rien. */
function Wave({ recording }: { recording: Recording }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const element = canvas.current;
    const context = element?.getContext("2d");
    if (!element || !context) return;
    const levels: number[] = [];
    const timer = setInterval(() => {
      const { width, height } = element.getBoundingClientRect();
      const scale = window.devicePixelRatio;
      const room = Math.ceil(width / (BAR + GAP));
      levels.push(recording.level());
      levels.splice(0, levels.length - room);
      element.width = width * scale;
      element.height = height * scale;
      context.scale(scale, scale);
      context.fillStyle = getComputedStyle(element).color;
      levels.forEach((level, index) => {
        const tall = Math.max(BAR, level * height);
        const x = width - (levels.length - index) * (BAR + GAP) + GAP;
        context.beginPath();
        context.roundRect(x, (height - tall) / 2, BAR, tall, BAR / 2);
        context.fill();
      });
    }, STEP_MS);
    return () => clearInterval(timer);
  }, [recording]);
  return <canvas ref={canvas} aria-hidden="true" />;
}

function Recorder({ recording, since }: { recording: Recording; since: number }) {
  const [now, setNow] = useState(since);
  const [silent, setSilent] = useState(false);
  useEffect(() => {
    let heard = performance.now();
    const timer = setInterval(() => {
      const at = performance.now();
      if (recording.level() > 0.12) heard = at;
      setNow(at);
      setSilent(at - heard > SILENT_MS);
    }, 200);
    return () => clearInterval(timer);
  }, [recording]);
  return (
    <>
      <Wave recording={recording} />
      <p role="status" className={silent ? css.silent : "visually-hidden"}>
        {silent ? text.silent : text.recording}
      </p>
      <time>{clock(now - since)}</time>
    </>
  );
}

/** Prend la place du champ pendant la dictée. */
export function VoiceBar({
  state,
  onFinish,
  onCancel,
}: {
  state: Exclude<Dictation, { step: "idle" | "failed" }>;
  onFinish: () => void;
  onCancel: () => void;
}) {
  const recording = state.step === "recording";
  const bar = useRef<HTMLDivElement>(null);
  const last = useRef<HTMLButtonElement>(null);
  // Le clavier suit : Entrée termine, Échap abandonne, à chaque étape.
  useEffect(() => {
    (recording ? last : bar).current?.focus();
  }, [recording]);
  return (
    <div
      ref={bar}
      className={css.bar}
      role="group"
      aria-label={text.title}
      tabIndex={-1}
      // À la descente : l'infobulle du bouton garderait sinon ce premier Échap pour elle.
      onKeyDownCapture={(event) => {
        if (event.key !== "Escape") return;
        event.preventDefault();
        event.stopPropagation();
        onCancel();
      }}
    >
      <IconButton label={text.cancel} combo="esc" side="top" onClick={onCancel}>
        <X size={16} />
      </IconButton>
      {state.step === "recording" ? (
        <Recorder recording={state.recording} since={state.since} />
      ) : (
        <p role="status">
          <Spinner />
          {state.step === "asking" ? text.asking : text.writing}
        </p>
      )}
      {recording && (
        <IconButton
          ref={last}
          label={text.finish}
          combo="enter"
          side="top"
          variant="primary"
          onClick={onFinish}
        >
          <Check size={16} weight="bold" />
        </IconButton>
      )}
    </div>
  );
}
