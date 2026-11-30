import { createRoot } from "solid-js";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  createRefreshScheduler,
  localHandle,
  MAX_BACKOFF_MS,
  parseRefresh,
  type RefreshHandle,
  type Scheduler,
  updatedAgo,
} from "./refresh";

const S = 1000;
const M = 60 * S;

let hidden = false;
const setHidden = (v: boolean) => {
  hidden = v;
  document.dispatchEvent(new Event("visibilitychange"));
};

let dispose: () => void = () => {};
/** A scheduler with zero jitter unless `random` is given, inside a reactive root. */
function scheduler(random: () => number = () => 0.5): Scheduler {
  return createRoot((d) => {
    const s = createRefreshScheduler({ random });
    dispose = () => {
      s.dispose();
      d();
    };
    return s;
  });
}

/** A registered slot whose run starts a fetch; `finish(ok)` completes the oldest open one. */
function slot(s: Scheduler, key: string, intervalMs: number | null) {
  const runs = { count: 0 };
  let h!: RefreshHandle;
  h = s.register(key, intervalMs, () => {
    runs.count += 1;
    h.started();
  });
  const finish = (ok = true) => h.finished(ok);
  /** The mount run: started and finished now. */
  const mounted = (ok = true) => {
    h.started();
    h.finished(ok);
  };
  return { h, runs, finish, mounted };
}

beforeEach(() => {
  vi.useFakeTimers();
  hidden = false;
  Object.defineProperty(document, "hidden", { configurable: true, get: () => hidden });
  // jsdom reports an unfocused document; the app normally mounts focused.
  vi.spyOn(document, "hasFocus").mockReturnValue(true);
});

afterEach(() => {
  dispose();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

describe("parseRefresh", () => {
  it("parse_refresh_matches_rust", () => {
    expect(parseRefresh("30s")).toBe(30 * S);
    expect(parseRefresh("5m")).toBe(5 * M);
    expect(parseRefresh("2h")).toBe(2 * 60 * M);
    for (const bad of ["", "m", "0s", "5", "5 m", "-5m", "5d", "1.5m", "fast"]) {
      expect(parseRefresh(bad), bad).toBeNull();
    }
    expect(parseRefresh(null)).toBeNull();
    expect(parseRefresh(undefined)).toBeNull();
    expect(parseRefresh("5s")).toBe(15 * S);
  });
});

describe("updatedAgo", () => {
  it("updated_ago_formats", () => {
    expect(updatedAgo(0, 59 * S)).toBe("updated just now");
    expect(updatedAgo(0, 120 * S)).toBe("updated 2m ago");
    expect(updatedAgo(0, 3 * 60 * M)).toBe("updated 3h ago");
  });
});

describe("createRefreshScheduler", () => {
  it("interval_respected", () => {
    const s = scheduler();
    const a = slot(s, "a", 30 * S);
    a.mounted();
    vi.advanceTimersByTime(29 * S);
    expect(a.runs.count).toBe(0);
    vi.advanceTimersByTime(2 * S);
    expect(a.runs.count).toBe(1);
  });

  it("jitter_within_10_percent", () => {
    const low = scheduler(() => 0);
    const a = slot(low, "a", 30 * S);
    a.mounted();
    vi.advanceTimersByTime(26 * S);
    expect(a.runs.count).toBe(0);
    vi.advanceTimersByTime(1 * S);
    expect(a.runs.count).toBe(1);
    dispose();

    const high = scheduler(() => 1);
    const b = slot(high, "b", 30 * S);
    b.mounted();
    vi.advanceTimersByTime(32 * S);
    expect(b.runs.count).toBe(0);
    vi.advanceTimersByTime(1 * S);
    expect(b.runs.count).toBe(1);
  });

  it("no_refresh_never_scheduled", () => {
    const s = scheduler();
    const a = slot(s, "a", null);
    a.mounted();
    vi.advanceTimersByTime(60 * M);
    expect(a.runs.count).toBe(0);
  });

  it("never_run_is_not_due", () => {
    const s = scheduler();
    const a = slot(s, "a", 30 * S);
    vi.advanceTimersByTime(5 * M);
    expect(a.runs.count).toBe(0);
  });

  it("pause_on_hidden", () => {
    const s = scheduler();
    const a = slot(s, "a", 30 * S);
    a.mounted();
    setHidden(true);
    vi.advanceTimersByTime(5 * M);
    expect(a.runs.count).toBe(0);
  });

  it("edit_pauses", () => {
    const s = scheduler();
    const a = slot(s, "a", 30 * S);
    a.mounted();
    s.setEditing(true);
    vi.advanceTimersByTime(5 * M);
    expect(a.runs.count).toBe(0);
    s.setEditing(false);
    vi.advanceTimersByTime(1 * S);
    expect(a.runs.count).toBe(1);
  });

  it("resume_runs_overdue_once", () => {
    const s = scheduler();
    const a = slot(s, "a", 30 * S);
    a.mounted();
    setHidden(true);
    vi.advanceTimersByTime(10 * M);
    setHidden(false);
    vi.advanceTimersByTime(1 * S);
    expect(a.runs.count).toBe(1);
    a.finish();
    vi.advanceTimersByTime(29 * S);
    expect(a.runs.count).toBe(1);
    vi.advanceTimersByTime(2 * S);
    expect(a.runs.count).toBe(2);
  });

  it("unfocused_pauses_after_a_minute", () => {
    const s = scheduler();
    const a = slot(s, "a", 30 * S);
    a.mounted();
    window.dispatchEvent(new Event("blur"));
    vi.advanceTimersByTime(31 * S);
    expect(a.runs.count).toBe(1);
    a.finish();
    vi.advanceTimersByTime(30 * S); // 61s after blur: paused from here
    const before = a.runs.count;
    vi.advanceTimersByTime(5 * M);
    expect(a.runs.count).toBe(before);
    window.dispatchEvent(new Event("focus"));
    vi.advanceTimersByTime(1 * S);
    expect(a.runs.count).toBe(before + 1);
  });

  it("short_blur_does_not_pause", () => {
    const s = scheduler();
    const a = slot(s, "a", 30 * S);
    a.mounted();
    window.dispatchEvent(new Event("blur"));
    vi.advanceTimersByTime(20 * S);
    window.dispatchEvent(new Event("focus"));
    for (let i = 0; i < 4; i++) {
      vi.advanceTimersByTime(31 * S);
      a.finish();
    }
    expect(a.runs.count).toBe(4);
  });

  it("starts_paused_when_hidden", () => {
    hidden = true;
    const s = scheduler();
    const a = slot(s, "a", 30 * S);
    a.mounted();
    vi.advanceTimersByTime(5 * M);
    expect(a.runs.count).toBe(0);
  });

  it("no_overlap_and_one_run_at_a_time", () => {
    const s = scheduler();
    const a = slot(s, "a", 30 * S);
    const b = slot(s, "b", 30 * S);
    a.mounted();
    b.mounted();
    vi.advanceTimersByTime(31 * S);
    expect(a.runs.count + b.runs.count).toBe(1);
    vi.advanceTimersByTime(5 * M); // the first is still in flight
    expect(a.runs.count + b.runs.count).toBe(1);
    (a.runs.count ? a : b).finish();
    vi.advanceTimersByTime(1 * S);
    expect(a.runs.count).toBe(1);
    expect(b.runs.count).toBe(1);
  });

  it("backoff_and_reset", () => {
    const s = scheduler();
    const a = slot(s, "a", 30 * S);
    a.mounted(false); // next due after 60s
    vi.advanceTimersByTime(59 * S);
    expect(a.runs.count).toBe(0);
    vi.advanceTimersByTime(2 * S);
    expect(a.runs.count).toBe(1);
    a.finish(false); // next due after 120s
    vi.advanceTimersByTime(119 * S);
    expect(a.runs.count).toBe(1);
    vi.advanceTimersByTime(2 * S);
    expect(a.runs.count).toBe(2);
    a.finish(true); // back to 30s
    vi.advanceTimersByTime(31 * S);
    expect(a.runs.count).toBe(3);
  });

  it("backoff_caps_at_ten_minutes", () => {
    const s = scheduler();
    const a = slot(s, "a", 1 * M);
    for (let i = 0; i < 5; i++) {
      a.h.started();
      a.finish(false);
    }
    vi.advanceTimersByTime(MAX_BACKOFF_MS - 1 * S);
    expect(a.runs.count).toBe(0);
    vi.advanceTimersByTime(2 * S);
    expect(a.runs.count).toBe(1);
  });

  it("backoff_never_shortens_long_interval", () => {
    const s = scheduler();
    const a = slot(s, "a", 60 * M);
    a.mounted(false);
    vi.advanceTimersByTime(59 * M);
    expect(a.runs.count).toBe(0);
    vi.advanceTimersByTime(2 * M);
    expect(a.runs.count).toBe(1);
  });

  it("sync_rerun_resets_timer", () => {
    const s = scheduler();
    const a = slot(s, "a", 30 * S);
    a.mounted();
    vi.advanceTimersByTime(20 * S);
    a.mounted(); // a Sync now re-run, outside the ticker
    vi.advanceTimersByTime(25 * S); // t0+45s: the old timer would have fired at 30s
    expect(a.runs.count).toBe(0);
    vi.advanceTimersByTime(6 * S);
    expect(a.runs.count).toBe(1);
  });

  it("manual_refresh_runs_now", () => {
    const s = scheduler();
    const a = slot(s, "a", null);
    s.setEditing(true);
    a.h.refresh();
    expect(a.runs.count).toBe(1);
  });

  it("unregister_running_handle_frees_ticker", () => {
    const s = scheduler();
    const a = slot(s, "a", 30 * S);
    const b = slot(s, "b", 60 * S);
    a.mounted();
    b.mounted();
    vi.advanceTimersByTime(31 * S);
    expect(a.runs.count).toBe(1); // a is in flight
    a.h.unregister();
    vi.advanceTimersByTime(30 * S);
    expect(b.runs.count).toBe(1);
  });

  it("overlapping_fetches_count_correctly", () => {
    const s = scheduler();
    const a = slot(s, "a", 30 * S);
    a.h.started();
    a.h.started();
    expect(a.h.running()).toBe(true);
    a.finish();
    expect(a.h.running()).toBe(true);
    a.finish();
    expect(a.h.running()).toBe(false);
    a.finish();
    expect(a.h.running()).toBe(false);
    expect(a.h.lastRun()).not.toBeNull();
  });

  it("dispose_stops_ticking", () => {
    const s = scheduler();
    const a = slot(s, "a", 30 * S);
    a.mounted();
    s.dispose();
    vi.advanceTimersByTime(5 * M);
    expect(a.runs.count).toBe(0);
  });

  it("starts_unfocused_pauses_after_a_minute", () => {
    vi.mocked(document.hasFocus).mockReturnValue(false);
    const s = scheduler();
    const a = slot(s, "a", 2 * M);
    a.mounted();
    vi.advanceTimersByTime(5 * M);
    expect(a.runs.count).toBe(0);
    window.dispatchEvent(new Event("focus"));
    vi.advanceTimersByTime(1 * S);
    expect(a.runs.count).toBe(1);
  });

  it("set_interval_updates_in_place", () => {
    const s = scheduler();
    const a = slot(s, "a", null);
    a.mounted();
    vi.advanceTimersByTime(10 * S);
    a.h.setInterval(30 * S); // due 30s after the last run, not after the change
    vi.advanceTimersByTime(19 * S);
    expect(a.runs.count).toBe(0);
    vi.advanceTimersByTime(2 * S);
    expect(a.runs.count).toBe(1);
    a.finish();
    a.h.setInterval(null);
    vi.advanceTimersByTime(10 * M);
    expect(a.runs.count).toBe(1);
  });

  it("now_follows_the_ticker", () => {
    const s = scheduler();
    const t0 = s.now();
    vi.advanceTimersByTime(3 * S);
    expect(s.now() - t0).toBe(3 * S);
  });
});

describe("localHandle", () => {
  it("tracks_runs_without_scheduling", () => {
    const run = vi.fn();
    const h = localHandle(run);
    expect(h.lastRun()).toBeNull();
    h.started();
    expect(h.running()).toBe(true);
    h.finished(true);
    expect(h.running()).toBe(false);
    expect(h.lastRun()).toBe(Date.now());
    h.refresh();
    expect(run).toHaveBeenCalledTimes(1);
  });
});
