// Ce que jsdom ne fournit pas et que l'interface suppose présent. Réservé aux tests.
const nothing = () => undefined;

Object.assign(window, {
  matchMedia: (media: string) => ({
    media,
    matches: false,
    addEventListener: nothing,
    removeEventListener: nothing,
  }),
  ResizeObserver: class {
    observe = nothing;
    unobserve = nothing;
    disconnect = nothing;
  },
});

// jsdom ne sait pas animer : une animation y est finie dès qu'elle commence.
Object.assign(Element.prototype, {
  animate: () => {
    const animation = {
      cancel: nothing,
      finished: Promise.resolve(),
    } as unknown as Animation;
    queueMicrotask(() => {
      animation.onfinish?.(new Event("finish") as AnimationPlaybackEvent);
    });
    return animation;
  },
});
