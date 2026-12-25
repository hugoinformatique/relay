import { CaretDown, CaretUp, X } from "@phosphor-icons/react";
import { FitAddon } from "@xterm/addon-fit";
import { SearchAddon } from "@xterm/addon-search";
import { Unicode11Addon } from "@xterm/addon-unicode11";
import { WebLinksAddon } from "@xterm/addon-web-links";
import { WebglAddon } from "@xterm/addon-webgl";
import { Terminal } from "@xterm/xterm";
import "@xterm/xterm/css/xterm.css";
import { useEffect, useRef, useState } from "react";
import { isAppShortcut } from "@/lib/shortcuts";
import { t } from "@/lib/text";
import { Failure, transport, type TerminalHandle } from "@/lib/transport";
import { Button, IconButton, Spinner } from "@/ui";
import { claimFocus } from "@/ui/focus";
import { dark, palette, strong } from "./palette";
import { pictures, sendImage } from "../chat/images";
import { pasted } from "./paste";
import css from "./terminal.module.css";

type Phase =
  | { name: "opening" }
  | { name: "live" }
  | { name: "reconnecting" }
  | { name: "ended"; interrupted: boolean }
  | { name: "failed"; failure: Failure };

interface Props {
  server: string;
  session: string;
  /** Visible à l'écran. Un terminal caché continue de recevoir sa sortie. */
  active: boolean;
  /** Agent IA : Maj+Entrée y insère une ligne au lieu de valider. */
  multiline?: boolean;
  /** Le terminal affiche la session, ou dit pourquoi il ne le peut pas. */
  onReady?: () => void;
  onReopen?: () => void;
  onClose?: () => void;
}

const encoder = new TextEncoder();

export function TerminalView({
  server,
  session,
  active,
  multiline = false,
  onReady,
  onReopen,
  onClose,
}: Props) {
  const host = useRef<HTMLDivElement>(null);
  const tools = useRef<{ terminal: Terminal; fit: () => void; search: SearchAddon }>(null);
  const [phase, setPhase] = useState<Phase>({ name: "opening" });
  const [shown, setShown] = useState(false);
  const [searching, setSearching] = useState(false);
  /** Image collée que le serveur n'a pas prise. */
  const [refused, setRefused] = useState<Failure>();

  useEffect(() => {
    const element = host.current;
    if (!element) return;
    const terminal = new Terminal({
      theme: palette(),
      fontFamily: getComputedStyle(document.documentElement).getPropertyValue("--mono"),
      fontSize: 12.5,
      lineHeight: 1.25,
      cursorBlink: true,
      cursorStyle: "bar",
      cursorWidth: 2,
      scrollback: 10_000,
      allowProposedApi: true,
      minimumContrastRatio: strong?.matches ? 7 : 4.5,
      macOptionClickForcesSelection: true,
      drawBoldTextInBrightColors: false,
    });
    const fitter = new FitAddon();
    const search = new SearchAddon();
    terminal.loadAddon(fitter);
    terminal.loadAddon(search);
    terminal.loadAddon(new Unicode11Addon());
    terminal.unicode.activeVersion = "11";
    terminal.loadAddon(
      new WebLinksAddon((_event, url) => void transport().then((app) => app.openUrl(url))),
    );
    terminal.open(element);
    // Un texte copié peut contenir de quoi fermer le collage et lancer une commande.
    const paste = (event: ClipboardEvent) => {
      event.preventDefault();
      event.stopPropagation();
      const files = pictures(event.clipboardData);
      const text = event.clipboardData?.getData("text/plain");
      if (files.length > 0) void attach(files);
      else if (text) terminal.paste(pasted(text));
    };
    // Le chemin seul, un collage par image : c'est ainsi que les outils IA joignent un fichier.
    const attach = async (files: File[]) => {
      setRefused(undefined);
      try {
        for (const file of files) {
          const { path } = await sendImage(server, session, file);
          if (!gone) terminal.paste(path);
        }
      } catch (error) {
        if (!gone) setRefused(Failure.from(error));
      }
    };
    element.addEventListener("paste", paste, { capture: true });
    // WebGL dessine le texte hors de la page : les tests le lisent dans le terminal.
    if (__BRIDGE__) Object.assign(element, { terminal });

    let handle: TerminalHandle | undefined;
    // Frappes arrivées avant l'ouverture : elles partent dès que le terminal répond.
    let early: Uint8Array[] = [];
    const type = (data: Uint8Array) => {
      if (handle) handle.input(data);
      else early.push(data);
    };
    let gone = false;
    let live = false;
    let sent = "";
    const fit = () => {
      const size = fitter.proposeDimensions();
      if (!size || Number.isNaN(size.cols) || element.offsetParent === null) return;
      if (`${size.cols}x${size.rows}` !== sent && handle) {
        sent = `${size.cols}x${size.rows}`;
        handle.resize(size.cols, size.rows);
      }
      // La taille affichée est celle que l'agent confirme, partagée avec les autres appareils.
      if (!live) terminal.resize(size.cols, size.rows);
    };
    fit();

    terminal.attachCustomKeyEventHandler((event) => {
      if (isAppShortcut(event)) return false;
      if (multiline && event.key === "Enter" && event.shiftKey) {
        if (event.type === "keydown") type(encoder.encode("\n"));
        event.preventDefault();
        return false;
      }
      return true;
    });
    terminal.onData((data) => type(encoder.encode(data)));
    terminal.onBinary((data) => type(Uint8Array.from(data, (c) => c.charCodeAt(0))));

    void transport()
      .then((app) =>
        app.openTerminal(
          { server, session, cols: terminal.cols, rows: terminal.rows },
          {
            output: (data) => terminal.write(data, () => handle?.drawn(data.length)),
            snapshot: (data) => {
              terminal.reset();
              terminal.write(data, () => {
                handle?.drawn(data.length);
                terminal.scrollToBottom();
                setShown(true);
              });
            },
            notice: (notice) => {
              if (notice.type === "size") terminal.resize(notice.cols, notice.rows);
              else if (notice.type === "live") {
                live = true;
                setPhase({ name: "live" });
                setShown(true);
                sent = "";
                fit();
              } else if (notice.type === "reconnecting") setPhase({ name: "reconnecting" });
              else if (notice.type === "ended")
                setPhase({ name: "ended", interrupted: notice.interrupted });
              else setPhase({ name: "failed", failure: Failure.from(notice.failure) });
            },
          },
        ),
      )
      .then((opened) => {
        if (gone) {
          opened.close();
          return;
        }
        handle = opened;
        for (const data of early) opened.input(data);
        early = [];
        const { foreground = "", background = "" } = palette();
        opened.theme(foreground, background);
        fit();
      })
      .catch((error: unknown) => setPhase({ name: "failed", failure: Failure.from(error) }));

    const follow = () => {
      terminal.options.theme = palette();
      const { foreground = "", background = "" } = palette();
      handle?.theme(foreground, background);
    };
    dark?.addEventListener("change", follow);
    let frame = 0;
    const observer = new ResizeObserver(() => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(fit);
    });
    observer.observe(element);
    tools.current = { terminal, fit, search };
    return () => {
      gone = true;
      tools.current = null;
      cancelAnimationFrame(frame);
      observer.disconnect();
      dark?.removeEventListener("change", follow);
      handle?.close();
      element.removeEventListener("paste", paste, { capture: true });
      terminal.dispose();
    };
  }, [server, session, multiline]);

  // Un seul terminal visible à la fois : lui seul occupe la carte graphique et le clavier.
  useEffect(() => {
    if (!active || !tools.current) return;
    const { terminal, fit } = tools.current;
    let webgl: WebglAddon | undefined;
    try {
      webgl = new WebglAddon();
      webgl.onContextLoss(() => webgl?.dispose());
      terminal.loadAddon(webgl);
    } catch {
      // Sans WebGL, xterm dessine avec le navigateur.
      webgl = undefined;
    }
    fit();
    claimFocus(terminal.textarea);
    return () => webgl?.dispose();
  }, [active, session]);

  useEffect(() => {
    if (!active) return;
    const open = () => setSearching(true);
    window.addEventListener("relay:find", open);
    return () => window.removeEventListener("relay:find", open);
  }, [active]);

  const stopped = phase.name === "ended" || phase.name === "failed";
  useEffect(() => {
    if (shown || stopped) onReady?.();
  }, [shown, stopped, onReady]);
  return (
    <div className={css.frame} data-phase={phase.name}>
      {searching && (
        <Search
          addon={() => tools.current?.search}
          onClose={() => {
            setSearching(false);
            tools.current?.search.clearDecorations();
            tools.current?.terminal.focus();
          }}
        />
      )}
      <div
        ref={host}
        className={css.screen}
        data-shown={shown || undefined}
        data-dim={stopped || phase.name === "reconnecting" || undefined}
      />
      {phase.name === "reconnecting" && (
        <div className={`glass ${css.strip}`} data-plain role="status">
          <Spinner />
          {t.terminal.reconnecting}
        </div>
      )}
      {phase.name === "live" && refused && (
        <div className={`glass ${css.strip}`} role="alert">
          {t.failure(refused.code).what}
          <Button onClick={() => setRefused(undefined)}>{t.common.close}</Button>
        </div>
      )}
      {phase.name === "ended" && (
        <div className={`glass ${css.strip}`} role="status">
          {phase.interrupted ? t.terminal.interrupted : t.terminal.ended}
          {phase.interrupted && onReopen ? (
            <Button variant="primary" onClick={onReopen}>
              {t.terminal.reopen}
            </Button>
          ) : (
            onClose && <Button onClick={onClose}>{t.common.close}</Button>
          )}
        </div>
      )}
      {phase.name === "failed" && (
        <div className={`glass ${css.strip}`} role="alert">
          {t.failure(phase.failure.code).what}
          {phase.failure.code === "session_interrupted" && onReopen ? (
            <Button variant="primary" onClick={onReopen}>
              {t.terminal.reopen}
            </Button>
          ) : (
            onClose && <Button onClick={onClose}>{t.common.close}</Button>
          )}
        </div>
      )}
    </div>
  );
}

function Search({ addon, onClose }: { addon: () => SearchAddon | undefined; onClose: () => void }) {
  const [query, setQuery] = useState("");
  const find = (back: boolean, text = query) => {
    const options = { incremental: !back && text !== query };
    if (back) addon()?.findPrevious(text, options);
    else addon()?.findNext(text, options);
  };
  return (
    <div className={`glass ${css.search}`} role="search">
      <input
        autoFocus
        aria-label={t.terminal.find}
        placeholder={t.terminal.find}
        value={query}
        onChange={(event) => {
          setQuery(event.target.value);
          find(false, event.target.value);
        }}
        onKeyDown={(event) => {
          if (event.key === "Enter") find(event.shiftKey);
          else if (event.key === "Escape") onClose();
        }}
      />
      <IconButton label={t.terminal.findPrevious} onClick={() => find(true)}>
        <CaretUp size={14} />
      </IconButton>
      <IconButton label={t.terminal.findNext} onClick={() => find(false)}>
        <CaretDown size={14} />
      </IconButton>
      <IconButton label={t.common.close} onClick={onClose}>
        <X size={14} />
      </IconButton>
    </div>
  );
}
