import { useEffect, useMemo, useSyncExternalStore } from "react";
import type { Chat, ChatCommand, ChatItem, ChatReply } from "@/lib/api";
import { api, onChat } from "@/lib/server";
import type { Failure } from "@/lib/transport";
import type { Attachment } from "./images";
import { useQuery } from "@tanstack/react-query";

export interface Outgoing {
  id: number;
  text: string;
  images: Attachment[];
  /** Dernier message de l'utilisateur connu au moment de l'envoi. */
  after: number;
}

export interface Conversation {
  chat: Chat | undefined;
  failure: Failure | undefined;
  /** Envoyés, pas encore repris par l'outil. */
  outgoing: Outgoing[];
}

/** Fusionne une réponse avec ce qui est déjà connu : seuls les éléments touchés changent d'objet. */
export function merge(known: Chat | undefined, next: Chat): Chat {
  if (!known || next.full || known.epoch !== next.epoch) return next;
  if (next.items.length === 0 && next.removed.length === 0) {
    return { ...next, items: known.items, has_earlier: known.has_earlier };
  }
  const items = new Map(known.items.map((item) => [item.id, item]));
  for (const id of next.removed) items.delete(id);
  for (const item of next.items) items.set(item.id, item);
  return {
    ...next,
    has_earlier: known.has_earlier,
    items: [...items.values()].sort((a, b) => a.order - b.order),
  };
}

const lastUser = (items: ChatItem[]) =>
  items.findLast((item) => item.content.type === "user")?.order ?? -1;

/**
 * Une conversation suivie en direct. Les événements arrivent parfois plus vite que les réponses :
 * une lecture en cours va à son terme, puis une seule autre rattrape tout le reste.
 */
class Reader {
  value: Conversation = { chat: undefined, failure: undefined, outgoing: [] };
  private listeners = new Set<() => void>();
  private reading = false;
  private again = false;
  private stop: (() => void) | undefined;
  private count = 0;

  constructor(
    private readonly server: string,
    private readonly session: string,
  ) {}

  subscribe = (listener: () => void) => {
    this.listeners.add(listener);
    this.stop ??= onChat((server, session) => {
      if (server === this.server && (!session || session === this.session)) void this.read();
    });
    if (this.listeners.size === 1) void this.read();
    return () => {
      this.listeners.delete(listener);
      if (this.listeners.size > 0) return;
      this.stop?.();
      this.stop = undefined;
    };
  };

  get = () => this.value;

  private set(next: Partial<Conversation>) {
    this.value = { ...this.value, ...next };
    for (const listener of this.listeners) listener();
  }

  private path(rest = "") {
    return `/v1/sessions/${this.session}/chat${rest}`;
  }

  async read(): Promise<void> {
    if (this.reading) {
      this.again = true;
      return;
    }
    this.reading = true;
    try {
      do {
        this.again = false;
        const { chat } = this.value;
        const since = chat ? `?epoch=${encodeURIComponent(chat.epoch)}&since=${chat.revision}` : "";
        const merged = merge(chat, await api<Chat>(this.server, "GET", this.path(since)));
        const seen = lastUser(merged.items);
        this.set({
          chat: merged,
          failure: undefined,
          outgoing: this.value.outgoing.filter(({ after }) => seen <= after),
        });
      } while (this.again && this.listeners.size > 0);
    } catch (failure) {
      this.set({ failure: failure as Failure });
    } finally {
      this.reading = false;
    }
  }

  async earlier(): Promise<void> {
    const { chat } = this.value;
    const first = chat?.items[0]?.order;
    if (!chat?.has_earlier || first === undefined) return;
    const past = await api<Chat>(this.server, "GET", this.path(`?before=${first}`));
    const now = this.value.chat;
    if (now?.epoch !== past.epoch) return;
    const known = new Set(now.items.map((item) => item.id));
    this.set({
      chat: {
        ...now,
        has_earlier: past.has_earlier,
        items: [...past.items.filter((item) => !known.has(item.id)), ...now.items],
      },
    });
  }

  async send(text: string, images: Attachment[] = []): Promise<void> {
    const id = ++this.count;
    const after = lastUser(this.value.chat?.items ?? []);
    this.set({ outgoing: [...this.value.outgoing, { id, text, images, after }] });
    try {
      await api(this.server, "POST", this.path("/messages"), {
        text,
        images: images.flatMap((image) => image.id ?? []),
      });
    } catch (failure) {
      this.set({ outgoing: this.value.outgoing.filter((message) => message.id !== id) });
      throw failure;
    }
  }

  interrupt = () => api(this.server, "POST", this.path("/interrupt"));

  async reply(request: string, reply: ChatReply): Promise<void> {
    await api(this.server, "POST", this.path(`/requests/${encodeURIComponent(request)}`), reply);
    const { chat } = this.value;
    // La demande part tout de suite ; la lecture suivante confirme.
    if (chat) {
      this.set({
        chat: { ...chat, requests: chat.requests.filter((other) => other.id !== request) },
      });
    }
    void this.read();
  }
}

const readers = new Map<string, Reader>();

export function useConversation(
  server: string,
  session: string,
): Conversation & { reader: Reader } {
  const reader = useMemo(() => {
    const key = `${server} ${session}`;
    const known = readers.get(key) ?? new Reader(server, session);
    readers.set(key, known);
    return known;
  }, [server, session]);
  const value = useSyncExternalStore(reader.subscribe, reader.get);
  return { ...value, reader };
}

/** Conversation d'un sous-agent, relue à chaque changement du fil principal. */
export function useAgentThread(server: string, session: string, agent: string) {
  const query = useQuery<Chat, Failure>({
    queryKey: [server, "chat-agent", session, agent],
    queryFn: () =>
      api<Chat>(server, "GET", `/v1/sessions/${session}/chat/agents/${encodeURIComponent(agent)}`),
  });
  const { refetch } = query;
  useEffect(
    () =>
      onChat((from, changed) => {
        if (from === server && (!changed || changed === session)) {
          void refetch({ cancelRefetch: false });
        }
      }),
    [server, session, refetch],
  );
  return query;
}

export function useCommands(server: string, session: string, wanted: boolean) {
  return useQuery<ChatCommand[], Failure>({
    queryKey: [server, "chat-commands", session],
    queryFn: () => api<ChatCommand[]>(server, "GET", `/v1/sessions/${session}/chat/commands`),
    enabled: wanted,
    staleTime: 5 * 60_000,
  });
}
