import { useCallback, useEffect, useRef, useState } from "react";
import type { Schemas } from "@/lib/api";
import { useApi } from "@/lib/server";
import { call, Failure } from "@/lib/transport";
import { LONGEST_MS, record, type Recording } from "./recorder";

export type VoiceStatus = Schemas["VoiceStatus"];
export const VOICE = "/v1/voice";

/** Service choisi sur ce serveur. Rien si son agent est trop ancien pour la dictée. */
export const useVoice = (server: string) => useApi<VoiceStatus>(server, "voice", VOICE).data;

export type Dictation =
  | { step: "idle" }
  | { step: "asking" }
  | { step: "recording"; recording: Recording; since: number }
  | { step: "writing" }
  /** `audio` : l'enregistrement est gardé, pour réessayer sans tout redire. */
  | { step: "failed"; failure: Failure; audio?: string };

/**
 * Place un texte dicté dans un brouillon, à l'endroit du curseur, avec les espaces qui manquent.
 * Rend aussi la position qui suit le texte ajouté.
 */
export function insert(draft: string, at: number, spoken: string): [string, number] {
  const before = draft.slice(0, at);
  const after = draft.slice(at);
  const lead = before && !/\s$/.test(before) ? " " : "";
  const trail = after && !/^[\s.,;:!?)]/.test(after) ? " " : "";
  const added = lead + spoken.trim() + trail;
  return [before + added + after, before.length + added.length];
}

/** Une seule dictée à la fois : la grande fenêtre et le panneau se le disent. */
const microphone =
  typeof BroadcastChannel === "undefined" ? undefined : new BroadcastChannel("relay:mic");

/** Du micro au texte. `onText` reçoit ce qui a été dit, jamais vide. */
export function useDictation(server: string, onText: (text: string) => void) {
  const [state, setState] = useState<Dictation>({ step: "idle" });
  // Change à chaque essai : une réponse arrivée après un abandon ne doit rien écrire.
  const attempt = useRef(0);
  const open = useRef<Recording>(undefined);
  const write = useRef(onText);
  useEffect(() => {
    write.current = onText;
  });

  const cancel = useCallback(() => {
    attempt.current += 1;
    open.current?.cancel();
    open.current = undefined;
    setState({ step: "idle" });
  }, []);
  useEffect(
    () => () => {
      attempt.current += 1;
      open.current?.cancel();
    },
    [],
  );

  const send = useCallback(
    async (load: () => Promise<string>) => {
      const mine = ++attempt.current;
      setState({ step: "writing" });
      let audio: string | undefined;
      try {
        audio = await load();
        const { text } = await call<Schemas["Transcript"]>("voice_send", { server, data: audio });
        if (attempt.current !== mine) return;
        if (!text.trim()) throw new Failure("nothing_heard");
        setState({ step: "idle" });
        write.current(text);
      } catch (error) {
        if (attempt.current !== mine) return;
        const failure = Failure.from(error);
        // Rejouer un silence donnerait encore un silence.
        const kept = failure.code === "nothing_heard" ? undefined : audio;
        setState({ step: "failed", failure, audio: kept });
      }
    },
    [server],
  );

  const start = useCallback(async () => {
    const mine = ++attempt.current;
    microphone?.postMessage("start");
    setState({ step: "asking" });
    try {
      const recording = await record();
      if (attempt.current !== mine) {
        recording.cancel();
        return;
      }
      open.current = recording;
      setState({ step: "recording", recording, since: performance.now() });
    } catch (error) {
      if (attempt.current === mine) setState({ step: "failed", failure: Failure.from(error) });
    }
  }, []);

  const finish = useCallback(() => {
    const recording = open.current;
    open.current = undefined;
    if (recording) void send(recording.stop);
  }, [send]);

  // L'autre fenêtre commence à dicter : ce qui a été dit ici est gardé et transcrit.
  useEffect(() => {
    microphone?.addEventListener("message", finish);
    return () => microphone?.removeEventListener("message", finish);
  }, [finish]);

  const recording = state.step === "recording";
  useEffect(() => {
    if (!recording) return;
    const timer = setTimeout(finish, LONGEST_MS);
    return () => clearTimeout(timer);
  }, [recording, finish]);

  const retry = (audio: string) => void send(() => Promise.resolve(audio));
  return { state, start, finish, cancel, retry };
}
