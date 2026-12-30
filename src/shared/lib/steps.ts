/** Steps of a value that is changed with the mouse, and how often a sliding value may be written. */
export const STEPS = [-100, -10, -1, 1, 10, 100] as const;

export const within = (n: number, min: number, max: number): number => Math.min(max, Math.max(min, Math.round(n)));

/**
 * Sends at most one value in `every` milliseconds and always the last one: each write goes to the PLC
 * and into the audit log.
 */
export function paced(send: (n: number) => unknown, every = 200): { push: (n: number) => void; flush: () => void } {
  let waiting: number | null = null;
  let timer: ReturnType<typeof setTimeout> | undefined;
  const go = () => {
    timer = undefined;
    if (waiting === null) return;
    const n = waiting;
    waiting = null;
    timer = setTimeout(go, every);
    void send(n);
  };
  return {
    push(n) {
      waiting = n;
      if (timer === undefined) go();
    },
    flush() {
      clearTimeout(timer);
      timer = undefined;
      if (waiting === null) return;
      const n = waiting;
      waiting = null;
      void send(n);
    },
  };
}
