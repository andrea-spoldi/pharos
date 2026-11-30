import { type Accessor, createContext, createSignal } from "solid-js";

/**
 * The refresh scheduler for the visible dashboard (T-028, D-043): one ticker, not one per widget.
 * Each runnable leaf registers a handle; its fetches (mount, manual, a Sync now re-run, or one the
 * ticker started) report `started`/`finished`, so the scheduler knows what is in flight and when
 * each slot last ran. The ticker starts at most one due run, and only while nothing is in flight:
 * a command or http run holds the engine lock up to its timeout.
 */

/** The shortest refresh; lint refuses less (`refresh-too-short`). */
export const MIN_REFRESH_MS = 15_000;
/** Error backoff stops doubling here (or at the widget's own interval, if longer). */
export const MAX_BACKOFF_MS = 600_000;
/** How long the window may be unfocused before refreshing pauses. */
export const UNFOCUSED_GRACE_MS = 60_000;
export const TICK_MS = 1_000;

const UNIT_MS: Record<string, number> = { s: 1_000, m: 60_000, h: 3_600_000 };

/** `<n>s|m|h` with n > 0, as Rust `parse_duration`, in ms (at least 15s); null if absent or malformed. */
export function parseRefresh(s: string | null | undefined): number | null {
  const m = s ? /^(\d+)([smh])$/.exec(s) : null;
  if (!m) return null;
  const n = Number(m[1]);
  if (!(n > 0)) return null;
  return Math.max(n * UNIT_MS[m[2]], MIN_REFRESH_MS);
}

/** "updated just now", "updated 2m ago", "updated 3h ago". */
export function updatedAgo(lastRun: number, now: number): string {
  const mins = Math.floor((now - lastRun) / 60_000);
  if (mins < 1) return "updated just now";
  if (mins < 60) return `updated ${mins}m ago`;
  return `updated ${Math.floor(mins / 60)}h ago`;
}

export type RefreshHandle = {
  /** A fetch for this slot began. */
  started(): void;
  /** A fetch for this slot ended; `ok` = it succeeded. Resets the slot's timer. */
  finished(ok: boolean): void;
  running: Accessor<boolean>;
  lastRun: Accessor<number | null>;
  /** Run now (the header's Refresh), whatever the pause state. */
  refresh(): void;
  /** A sync changed `spec.refresh`: re-time this slot from its last run, keeping its state. */
  setInterval(ms: number | null): void;
  unregister(): void;
};

export type Scheduler = {
  register(key: string, intervalMs: number | null, run: () => void): RefreshHandle;
  setEditing(on: boolean): void;
  /** The ticker's clock, for relative labels. */
  now: Accessor<number>;
  dispose(): void;
};

type Slot = {
  intervalMs: number | null;
  run: () => void;
  inFlight: Accessor<number>;
  failures: number;
  due: number | null;
};

/** Counts fetches and records the last one's end; shared by both handle kinds. */
function tracker(onFinished: (ok: boolean) => void) {
  const [inFlight, setInFlight] = createSignal(0);
  const [lastRun, setLastRun] = createSignal<number | null>(null);
  return {
    inFlight,
    lastRun,
    running: () => inFlight() > 0,
    started: () => setInFlight((n) => n + 1),
    finished: (ok: boolean) => {
      setInFlight((n) => Math.max(0, n - 1));
      setLastRun(Date.now());
      onFinished(ok);
    },
  };
}

/** A handle with no scheduler: tracks runs, never schedules (a frame outside a dashboard). */
export function localHandle(run: () => void = () => {}): RefreshHandle {
  const t = tracker(() => {});
  return {
    started: t.started,
    finished: t.finished,
    running: t.running,
    lastRun: t.lastRun,
    refresh: run,
    setInterval: () => {},
    unregister: () => {},
  };
}

export function createRefreshScheduler(opts: { random?: () => number; doc?: Document; win?: Window } = {}): Scheduler {
  const random = opts.random ?? Math.random;
  const doc = opts.doc ?? document;
  const win = opts.win ?? window;
  const slots = new Map<string, Slot>();
  const [now, setNow] = createSignal(Date.now());
  let hidden = doc.hidden;
  let unfocused = false;
  let editing = false;
  let graceTimer: ReturnType<typeof setTimeout> | undefined;

  const onVisibility = () => {
    hidden = doc.hidden;
  };
  const onBlur = () => {
    clearTimeout(graceTimer);
    graceTimer = setTimeout(() => {
      unfocused = true;
    }, UNFOCUSED_GRACE_MS);
  };
  const onFocus = () => {
    clearTimeout(graceTimer);
    unfocused = false;
  };
  doc.addEventListener("visibilitychange", onVisibility);
  win.addEventListener("blur", onBlur);
  win.addEventListener("focus", onFocus);
  // Mounted in an app the user already left: no blur will come, so start the grace period now.
  if (!doc.hasFocus()) onBlur();

  const tick = () => {
    const t = Date.now();
    setNow(t);
    if (hidden || unfocused || editing) return;
    let next: Slot | undefined;
    for (const s of slots.values()) {
      if (s.inFlight() > 0) return;
      if (s.due !== null && s.due <= t && (!next || s.due < (next.due as number))) next = s;
    }
    next?.run();
  };
  const timer = setInterval(tick, TICK_MS);

  return {
    register(key, intervalMs, run) {
      const slot: Slot = { intervalMs, run, inFlight: () => 0, failures: 0, due: null };
      /** Due after `from` by the (backed-off, jittered) interval; never with no interval. */
      const retime = (from: number | null) => {
        if (slot.intervalMs === null || from === null) {
          slot.due = null;
          return;
        }
        const cap = Math.max(slot.intervalMs, MAX_BACKOFF_MS);
        const base = Math.min(slot.intervalMs * 2 ** slot.failures, cap);
        slot.due = from + base * (0.9 + 0.2 * random());
      };
      const t = tracker((ok) => {
        slot.failures = ok ? 0 : slot.failures + 1;
        retime(Date.now());
      });
      slot.inFlight = t.inFlight;
      slots.set(key, slot);
      return {
        started: t.started,
        finished: t.finished,
        running: t.running,
        lastRun: t.lastRun,
        refresh: () => slot.run(),
        setInterval: (ms) => {
          if (ms === slot.intervalMs) return;
          slot.intervalMs = ms;
          retime(t.lastRun());
        },
        unregister: () => {
          if (slots.get(key) === slot) slots.delete(key);
        },
      };
    },
    setEditing(on) {
      editing = on;
    },
    now,
    dispose() {
      clearInterval(timer);
      clearTimeout(graceTimer);
      doc.removeEventListener("visibilitychange", onVisibility);
      win.removeEventListener("blur", onBlur);
      win.removeEventListener("focus", onFocus);
    },
  };
}

/** The visible dashboard's scheduler; absent outside one. */
export const RefreshContext = createContext<Scheduler>();
