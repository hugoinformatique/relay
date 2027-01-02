import { Dialog as Base } from "@base-ui/react/dialog";
import { Menu as BaseMenu } from "@base-ui/react/menu";
import { Popover as BasePopover } from "@base-ui/react/popover";
import { Tooltip } from "@base-ui/react/tooltip";
import {
  CaretUpDown,
  Check,
  Copy,
  HardDrives,
  Info,
  Laptop,
  Warning,
  WarningCircle,
} from "@phosphor-icons/react";
import { CaretRight } from "./directed";
import {
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
  type ComponentProps,
  type KeyboardEvent,
  type ReactElement,
  type ReactNode,
  type Ref,
} from "react";
import { next as forward, previous } from "@/lib/language";
import { MAC } from "@/lib/platform";
import { t } from "@/lib/text";
import type { Failure } from "@/lib/transport";
import { lastPress } from "@/lib/press";
import { dropClaim, focusAfter } from "./focus";
import { boxOfElement, Drop, Pair, pour } from "./Water";
import css from "./ui.module.css";

const names = (...parts: (string | false | undefined)[]) => parts.filter(Boolean).join(" ");

export function Spinner() {
  return <span className={css.spinner} aria-hidden="true" />;
}

/** Vrai après un court délai : une réponse rapide ne montre pas d'attente. */
function useSpinning(busy: boolean): boolean {
  const [spinning, setSpinning] = useState(false);
  useEffect(() => {
    if (!busy) return;
    const timer = setTimeout(() => setSpinning(true), 120);
    return () => {
      clearTimeout(timer);
      setSpinning(false);
    };
  }, [busy]);
  return busy && spinning;
}

interface ButtonProps extends Omit<ComponentProps<"button">, "disabled"> {
  variant?: "primary" | "quiet" | "plain" | "danger";
  size?: "large" | "square";
  busy?: boolean;
  disabled?: boolean;
}

export function Button({
  variant = "quiet",
  size,
  busy = false,
  disabled = false,
  className,
  children,
  onClick,
  type = "button",
  ...rest
}: ButtonProps) {
  const spinning = useSpinning(busy);
  const blocked = busy || disabled;
  return (
    <button
      {...rest}
      type={type}
      className={names(
        css.button,
        variant !== "plain" && css[variant],
        size && css[size],
        className,
      )}
      // Un bouton réellement désactivé perdrait le focus clavier pendant l'attente.
      aria-disabled={blocked || rest["aria-disabled"]}
      aria-busy={busy || undefined}
      data-spinning={spinning || undefined}
      onClick={(event) => {
        if (blocked) event.preventDefault();
        else onClick?.(event);
      }}
    >
      <span className={css.label}>{children}</span>
      {spinning && <Spinner />}
    </button>
  );
}

/** Affiche `mod+shift+k` avec les symboles de la plateforme. */
export function keys(combo: string): string {
  const named = t.common.keys;
  const symbols: Record<string, string> = MAC
    ? { mod: "⌘", shift: "⇧", alt: "⌥", enter: "↵", esc: "Esc" }
    : { mod: "Ctrl+", shift: `${named.shift}+`, alt: "Alt+", enter: named.enter, esc: named.esc };
  const parts = combo.split("+");
  // Ailleurs que sur Mac, les raccourcis de l'app demandent aussi Maj : le terminal garde Ctrl seul.
  if (!MAC && parts[0] === "mod" && parts[1] !== "enter" && !parts.includes("shift")) {
    parts.splice(1, 0, "shift");
  }
  return parts.map((part) => symbols[part] ?? part.toUpperCase()).join("");
}

export function Kbd({ combo }: { combo: string }) {
  return (
    <kbd className={css.kbd} aria-hidden="true">
      {keys(combo)}
    </kbd>
  );
}

export function Hint({
  text,
  combo,
  children,
  side = "bottom",
}: {
  text: ReactNode;
  combo?: string;
  children: ReactElement;
  side?: "top" | "bottom" | "right";
}) {
  return (
    <Tooltip.Root>
      <Tooltip.Trigger render={children} />
      <Tooltip.Portal>
        <Tooltip.Positioner side={side} sideOffset={6}>
          <Tooltip.Popup className={names("glass", css.tooltip)}>
            {text}
            {combo && <Kbd combo={combo} />}
          </Tooltip.Popup>
        </Tooltip.Positioner>
      </Tooltip.Portal>
    </Tooltip.Root>
  );
}

export function IconButton({
  label,
  combo,
  side,
  hint,
  ...rest
}: ButtonProps & {
  label: string;
  combo?: string;
  side?: "top" | "bottom" | "right";
  /** Infobulle plus longue que le nom : pourquoi l'action n'est pas possible. */
  hint?: string;
}) {
  return (
    <Hint text={hint ?? label} combo={combo} side={side}>
      <Button variant="plain" size="square" aria-label={label} {...rest} />
    </Hint>
  );
}

interface FieldProps extends ComponentProps<"input"> {
  label: string;
  hint?: ReactNode;
  error?: string | null;
  /** Une adresse, un chemin, un nom de branche : de gauche à droite dans toutes les langues. */
  latin?: boolean;
  ref?: Ref<HTMLInputElement>;
}

export function Field({ label, hint, error, latin, className, ...rest }: FieldProps) {
  const id = useId();
  const described = error ? `${id}-error` : hint ? `${id}-hint` : undefined;
  return (
    <div className={names(css.field, className)}>
      <label className={css.caption} htmlFor={id}>
        {label}
      </label>
      <input
        autoComplete="off"
        autoCapitalize="off"
        autoCorrect="off"
        spellCheck={false}
        dir={latin ? "ltr" : rest.value ? "auto" : undefined}
        {...rest}
        id={id}
        className={css.input}
        aria-invalid={error ? true : undefined}
        aria-describedby={described}
      />
      {error ? (
        <p className={css.error} id={`${id}-error`} role="alert">
          {error}
        </p>
      ) : (
        hint && (
          <p className={css.hint} id={`${id}-hint`}>
            {hint}
          </p>
        )
      )}
    </div>
  );
}

/** Liste native : sur Mac, le menu, le clavier et la recherche par lettre sont ceux du système. */
export function Select({
  label,
  hiddenLabel = false,
  value,
  onChange,
  children,
}: {
  label: string;
  hiddenLabel?: boolean;
  value: string;
  onChange: (value: string) => void;
  children: ReactNode;
}) {
  const id = useId();
  return (
    <div className={css.field}>
      <label className={hiddenLabel ? "visually-hidden" : css.caption} htmlFor={id}>
        {label}
      </label>
      <div className={css.select}>
        <select id={id} value={value} onChange={(event) => onChange(event.target.value)}>
          {children}
        </select>
        <CaretUpDown size={13} aria-hidden="true" />
      </div>
    </div>
  );
}

export function Segments<Value extends string>({
  label,
  value,
  options,
  onChange,
  className,
}: {
  label: string;
  value: Value;
  /** `name` : le nom lu, quand `label` ne suffit pas. */
  options: { value: Value; label: ReactNode; name?: string }[];
  onChange: (value: Value) => void;
  className?: string | undefined;
}) {
  // Rien de choisi : le premier reste atteignable au clavier.
  const reached = options.find((option) => option.value === value)?.value ?? options[0]?.value;
  const group = useRef<HTMLDivElement>(null);
  const move = (event: KeyboardEvent) => {
    const step = { [forward()]: 1, ArrowDown: 1, [previous()]: -1, ArrowUp: -1 }[event.key];
    if (!step) return;
    event.preventDefault();
    const at = options.findIndex((option) => option.value === value);
    const index = (at + step + options.length) % options.length;
    const next = options[index];
    if (!next) return;
    onChange(next.value);
    group.current?.querySelectorAll("button")[index]?.focus();
  };
  return (
    <div
      ref={group}
      className={names(css.segments, className)}
      role="radiogroup"
      aria-label={label}
      onKeyDown={move}
    >
      <Drop selector="[aria-checked=true]" />
      {options.map((option) => (
        <button
          key={option.value}
          type="button"
          role="radio"
          className={css.segment}
          aria-checked={option.value === value}
          aria-label={option.name}
          tabIndex={option.value === reached ? 0 : -1}
          onClick={() => onChange(option.value)}
        >
          {option.label}
        </button>
      ))}
    </div>
  );
}

export function Notice({
  tone = "info",
  title,
  children,
  action,
}: {
  tone?: "info" | "warn" | "danger";
  title: string;
  children?: ReactNode;
  action?: ReactNode;
}) {
  const Icon = { info: Info, warn: Warning, danger: WarningCircle }[tone];
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    // Dans une fenêtre qui défile, une erreur peut naître hors de vue.
    if (tone === "danger" && box.current?.closest("[role=dialog]")) {
      box.current.scrollIntoView({ block: "nearest" });
    }
  }, [tone, title]);
  return (
    <div
      ref={box}
      className={css.notice}
      data-notice=""
      data-tone={tone}
      role={tone === "danger" ? "alert" : "status"}
    >
      <Icon size={16} aria-hidden="true" />
      <div>
        <strong>{title}</strong>
        {children && (typeof children === "string" ? <p>{children}</p> : children)}
      </div>
      {action}
    </div>
  );
}

/** Explique un échec avec les mots du catalogue, et garde la précision technique à portée. */
/** `action` : bouton court, à droite. `children` : sous l'explication, pour ce qui demande de la place. */
export function FailureNotice({
  failure,
  action,
  children,
}: {
  failure: Failure;
  action?: ReactNode;
  children?: ReactNode;
}) {
  const { what, fix } = t.failure(failure.code);
  return (
    <Notice tone="danger" title={what} action={action}>
      <p>{fix}</p>
      {children}
      {failure.detail && (
        <Disclosure label={t.common.technicalDetail}>
          <Technical>{failure.detail}</Technical>
        </Disclosure>
      )}
    </Notice>
  );
}

/** Sortie d'un outil, telle quelle : elle revient à la ligne et défile au lieu d'élargir l'écran. */
export function Technical({ children }: { children: string }) {
  return (
    <pre className={css.technical} tabIndex={0}>
      {children}
    </pre>
  );
}

/** Marche ou arrêt, sans autre validation. */
export function Switch({
  label,
  checked,
  disabled,
  onChange,
}: {
  label: string;
  checked: boolean;
  disabled?: boolean;
  onChange: () => void;
}) {
  return (
    <input
      type="checkbox"
      role="switch"
      className={css.switch}
      aria-label={label}
      checked={checked}
      disabled={disabled}
      onChange={onChange}
    />
  );
}

export function Disclosure({ label, children }: { label: string; children: ReactNode }) {
  return (
    <details className={css.disclosure}>
      <summary>
        <CaretRight size={11} weight="bold" aria-hidden="true" />
        {label}
      </summary>
      {children}
    </details>
  );
}

export function CopyButton({ text, label = t.common.copy }: { text: string; label?: string }) {
  const [copied, setCopied] = useState(false);
  useEffect(() => {
    if (!copied) return;
    const timer = setTimeout(() => setCopied(false), 1300);
    return () => clearTimeout(timer);
  }, [copied]);
  return (
    <>
      <IconButton
        label={copied ? t.common.copied : label}
        side="top"
        onClick={() => {
          void navigator.clipboard.writeText(text).then(() => setCopied(true));
        }}
      >
        {copied ? <Check size={15} /> : <Copy size={15} />}
      </IconButton>
      <span className="visually-hidden" role="status">
        {copied && t.common.copied}
      </span>
    </>
  );
}

export function Command({ children }: { children: string }) {
  return (
    <div className={css.command}>
      <code>{children}</code>
      <CopyButton text={children} label={t.common.copyCommand} />
    </div>
  );
}

/**
 * Contenu d'une fenêtre. À la fermeture, le focus revient là où il était, terminal compris, sauf si
 * l'action choisie l'a placé ailleurs.
 */
export function Popup(props: ComponentProps<typeof Base.Popup>) {
  const [before] = useState(() => document.activeElement);
  const popup = usePour();
  useEffect(dropClaim, []);
  return <Base.Popup ref={popup} finalFocus={() => focusAfter(popup.current, before)} {...props} />;
}

/** Ce que la prochaine fenêtre fermée rejoint, à la place du bouton dont elle est sortie. */
let bound: Pick<Parameters<typeof pour>[0], "to" | "tint"> | undefined;
export const pourInto = (goal: typeof bound) => {
  bound = goal;
};

/** La fenêtre suivante remplace celle-ci sur place : rien ne se referme ni ne se rouvre. */
let swapped = false;
let origin: ReturnType<typeof lastPress>;
export const swapDialog = () => {
  swapped = true;
};

const CORNER = 30;

/** La fenêtre sort du bouton touché, et y retourne quand elle se ferme. */
function usePour() {
  const popup = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const element = popup.current;
    const follows = swapped;
    const press = follows ? origin : lastPress();
    swapped = false;
    bound = undefined;
    let stop: (() => void) | undefined;
    if (element && follows) element.dataset.swapped = "";
    else if (element && press) {
      element.dataset.poured = "coming";
      stop = pour({
        from: press.box,
        to: () => boxOfElement(element),
        radius: CORNER,
        onEnd: () => delete element.dataset.poured,
      });
    }
    return () => {
      stop?.();
      if (swapped) {
        origin = press;
        return;
      }
      const from = boxOfElement(element);
      const goal = bound ?? (press && { to: () => boxOfElement(press.element) });
      bound = undefined;
      if (from && goal) pour({ from, radius: 99, ...goal });
    };
  }, []);
  return popup;
}

export function Dialog({
  open,
  onClose,
  title,
  children,
  footer,
  wide = false,
  ...popup
}: {
  open: boolean;
  onClose: () => void;
  title: ReactNode;
  children: ReactNode;
  footer?: ReactNode;
  className?: string | undefined;
  initialFocus?: ComponentProps<typeof Base.Popup>["initialFocus"];
  onKeyDown?: (event: KeyboardEvent) => void;
  /** Pour ce qui se lit en colonnes larges : des différences, un extrait. */
  wide?: boolean;
}) {
  return (
    <Base.Root open={open} onOpenChange={(next) => !next && onClose()}>
      <Base.Portal>
        <Base.Backdrop className={css.backdrop} />
        <Popup {...popup} className={names("glass", css.dialog, wide && css.wide, popup.className)}>
          <Base.Title>{title}</Base.Title>
          <div className={css.content}>{children}</div>
          {footer && <footer>{footer}</footer>}
        </Popup>
      </Base.Portal>
    </Base.Root>
  );
}

export function Menu({
  trigger,
  children,
  align = "start",
}: {
  trigger: ReactElement;
  children: ReactNode;
  align?: "start" | "end";
}) {
  return (
    <BaseMenu.Root>
      <BaseMenu.Trigger render={trigger} />
      <BaseMenu.Portal>
        <BaseMenu.Positioner align={align} sideOffset={4}>
          <BaseMenu.Popup className={names("glass", css.menu)}>{children}</BaseMenu.Popup>
        </BaseMenu.Positioner>
      </BaseMenu.Portal>
    </BaseMenu.Root>
  );
}

/** Petite surface de lecture ou de choix, qui sort de son bouton. */
export function Popover({
  trigger,
  label,
  side = "top",
  className,
  children,
}: {
  trigger: ReactElement;
  label: string;
  side?: "top" | "bottom";
  className?: string | undefined;
  children: (close: () => void) => ReactNode;
}) {
  const [open, setOpen] = useState(false);
  return (
    <BasePopover.Root open={open} onOpenChange={setOpen}>
      <BasePopover.Trigger render={trigger} />
      <BasePopover.Portal>
        <BasePopover.Positioner side={side} align="start" sideOffset={8} collisionPadding={12}>
          <BasePopover.Popup
            className={names("glass", css.menu, css.popover, className)}
            aria-label={label}
          >
            {children(() => setOpen(false))}
          </BasePopover.Popup>
        </BasePopover.Positioner>
      </BasePopover.Portal>
    </BasePopover.Root>
  );
}

export function MenuItem({
  icon,
  children,
  combo,
  note,
  current,
  tone,
  disabled,
  onSelect,
}: {
  icon?: ReactNode;
  children: ReactNode;
  combo?: string;
  /** Précision courte, au bout de la ligne. */
  note?: string | undefined;
  /** Déjà choisi. */
  current?: boolean;
  tone?: "danger";
  disabled?: boolean;
  onSelect: () => void;
}) {
  return (
    <BaseMenu.Item
      className={css.item}
      data-tone={tone}
      aria-current={current ?? undefined}
      disabled={disabled}
      onClick={onSelect}
    >
      {icon}
      <span>{children}</span>
      {note && <small>{note}</small>}
      {combo && <Kbd combo={combo} />}
    </BaseMenu.Item>
  );
}

export function MenuSeparator() {
  return <BaseMenu.Separator className={css.separator} />;
}

export function Empty({
  title,
  children,
  action,
}: {
  title: string;
  children?: string;
  action?: ReactNode;
}) {
  return (
    <div className={css.empty} data-empty>
      <h3>{title}</h3>
      {children && <p>{children}</p>}
      {action}
    </div>
  );
}

/** Ce Mac et le serveur : deux gouttes, reliées quand la liaison existe. */
export function Ends({
  joined,
  mac,
  server,
}: {
  joined: boolean;
  mac: ReactNode;
  server: ReactNode;
}) {
  return (
    <div className={css.ends}>
      <Pair joined={joined} />
      <div className={css.end}>
        <span className={css.lens}>
          <Laptop size={30} weight="light" aria-hidden="true" />
        </span>
        <div>{mac}</div>
      </div>
      <div className={css.end}>
        <span className={css.lens}>
          <HardDrives size={30} weight="light" aria-hidden="true" />
        </span>
        <div>{server}</div>
      </div>
    </div>
  );
}

export const Provider = Tooltip.Provider;
