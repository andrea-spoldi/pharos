import { createEffect, createSignal, For, type JSX, onCleanup, onMount, Show } from "solid-js";
import { Portal } from "solid-js/web";
import type { DashboardView, RepoSource } from "../bindings";
import { NewDashboardButton } from "./DashboardEditor";
import { sidebarMode, toggleSidebar } from "../sidebar";
import { BrandIcon } from "./BrandIcon";
import { shortCommit } from "./SyncReview";
import type { CatalogKind } from "../catalog";
import { shortcutBlocked } from "../shortcuts";

const label = (d: DashboardView) => d.metadata.title ?? d.metadata.name;

/** The rail's Catalog glyph: a short list of entries, drawn so it never reads as a monogram. */
function CatalogIcon() {
  return (
    <svg
      viewBox="0 0 16 16"
      width="14"
      height="14"
      fill="none"
      stroke="currentColor"
      stroke-width="1.5"
      stroke-linecap="round"
    >
      <rect x="2" y="2.5" width="3" height="3" rx="0.75" />
      <rect x="2" y="10.5" width="3" height="3" rx="0.75" />
      <path d="M7.5 4h6.5M7.5 12h6.5" />
    </svg>
  );
}

/** The pinned Home's glyph: a drawn house, so it never reads as a dashboard's monogram (T-047). */
export function HomeIcon() {
  return (
    <svg
      viewBox="0 0 16 16"
      width="14"
      height="14"
      fill="none"
      stroke="currentColor"
      stroke-width="1.5"
      stroke-linecap="round"
      stroke-linejoin="round"
    >
      <path d="M2.5 7.5 8 3l5.5 4.5" />
      <path d="M4 6.5V13h8V6.5" />
    </svg>
  );
}

/** The platform's `home` dashboard is pinned; the rest are the platform's, then the user's, each in list order. */
export function splitDashboards(list: DashboardView[]): {
  home?: DashboardView;
  platform: DashboardView[];
  mine: DashboardView[];
} {
  return {
    home: list.find((d) => d.id === HOME_ID),
    platform: list.filter((d) => d.origin === "platform" && d.id !== HOME_ID),
    mine: list.filter((d) => d.origin === "user"),
  };
}

const HOME_ID = "p:home";

/** `owner/repo` from the last two path segments of a git URL, `.git` stripped; the whole URL if it has fewer. */
export function repoName(url: string): string {
  const parts = url
    .replace(/\/+$/, "")
    .replace(/\.git$/, "")
    .split(/[/:]/)
    .filter(Boolean);
  return parts.length >= 2 ? parts.slice(-2).join("/") : url;
}

/**
 * Left navigation (T-047): the platform's Home pinned first, then one Dashboards group (the
 * platform's others, then the user's own with an outlined tile, then "+ New dashboard"), then
 * Catalog. Items navigate through `onOpen`; "+ New dashboard" hands the created one to `onCreated`.
 * The brand and source sit above; the sync status (always mounted, it is a live region), Sync now
 * and Settings sit in the footer. Before the first sync there are no dashboards to list.
 * In rail mode only icons are visible: every label stays in the accessibility tree (`.sr-only`)
 * and a tooltip names the item on hover and keyboard focus. Cmd/Ctrl+\ toggles rail and open.
 */
export function Sidebar(props: {
  dashboards: DashboardView[];
  current?: string;
  landing?: string;
  onOpen: (id: string) => void;
  onCreated: (d: DashboardView) => void;
  title: string;
  source: RepoSource;
  /** Sync progress or result; Home owns the text, the live region lives here. */
  status: JSX.Element;
  /** Absent while Sync now is not offered (never synced, or a plan is waiting for review). */
  onSync?: () => void;
  syncing: boolean;
  onSettings: () => void;
  settingsCurrent: boolean;
  neverSynced?: boolean;
  /** Catalog kinds present in the index, in sidebar order. */
  catalog?: CatalogKind[];
  /** The kind whose explorer or entity page is open. */
  catalogCurrent?: string;
  onCatalog?: (kind: string) => void;
  children?: JSX.Element;
}) {
  const groups = () => splitDashboards(props.dashboards);
  const rail = () => sidebarMode() === "rail";

  // One fixed-position tooltip for the whole rail: the column scrolls, so a positioned child would clip.
  const [tip, setTip] = createSignal<{ text: string; top: number; left: number }>();
  const showTip = (e: Event) => {
    if (!rail()) return;
    if (flyout()) return setTip(undefined);
    const el = e.target instanceof Element ? e.target.closest(".nav-item, .sync-icon, .sidebar-toggle") : null;
    if (!el) return setTip(undefined);
    const text =
      el.getAttribute("data-tip") ??
      el.getAttribute("aria-label") ??
      el.querySelector(".nav-label")?.textContent ??
      el.textContent ??
      "";
    const r = el.getBoundingClientRect();
    setTip({ text: text.trim(), top: r.top + r.height / 2, left: r.right + 8 });
  };

  // The rail's Catalog entry opens the kind list beside it (fixed, like the tooltip, so the
  // column's scrolling cannot clip it). Escape, a pick, a click outside or tabbing away close it.
  const [flyout, setFlyout] = createSignal<{ top: number; left: number }>();
  let catalogEntry: HTMLButtonElement | undefined;
  let flyoutEl: HTMLDivElement | undefined;
  const closeFlyout = (refocus: boolean) => {
    setFlyout(undefined);
    if (refocus) catalogEntry?.focus();
  };
  const toggleFlyout = (el: HTMLElement) => {
    if (flyout()) return closeFlyout(false);
    const r = el.getBoundingClientRect();
    setTip(undefined);
    setFlyout({ top: r.top, left: r.right + 8 });
  };

  // A mode change (the shortcut) while hovering must not leave a stale tooltip or kind list behind.
  createEffect(() => {
    if (!rail()) {
      setTip(undefined);
      setFlyout(undefined);
    }
  });

  onMount(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key === "\\" && !shortcutBlocked(e)) {
        e.preventDefault();
        toggleSidebar();
      }
    };
    const onDown = (e: MouseEvent) => {
      const t = e.target;
      if (flyout() && t instanceof Node && !flyoutEl?.contains(t) && !catalogEntry?.contains(t)) closeFlyout(false);
    };
    document.addEventListener("keydown", onKey);
    document.addEventListener("mousedown", onDown);
    onCleanup(() => {
      document.removeEventListener("keydown", onKey);
      document.removeEventListener("mousedown", onDown);
    });
  });

  const item = (d: DashboardView) => (
    <li>
      <button
        type="button"
        class="nav-item"
        aria-current={d.id === props.current ? "page" : undefined}
        data-tip={d.origin === "user" ? `${label(d)} · your dashboard` : undefined}
        onClick={() => props.onOpen(d.id)}
      >
        <span class="nav-mono" classList={{ mine: d.origin === "user" }} aria-hidden="true">
          <Show when={d.id === HOME_ID} fallback={label(d).charAt(0).toUpperCase()}>
            <HomeIcon />
          </Show>
        </span>
        <span class="nav-label" classList={{ "sr-only": rail() }}>
          {label(d)}
        </span>
        <Show when={d.origin === "user"}>
          {/* The space is its own text node: name computation trims a span's leading space. */}{" "}
          <span class="sr-only">(your dashboard)</span>
        </Show>
        <Show when={props.dashboards.length > 1 && d.id === props.landing}>
          {/* The star is decorative; the sr-only text puts the cue in the item's accessible name. */}
          <span class="landing-mark" aria-hidden="true" title="Landing dashboard">
            ★
          </span>
          <span class="sr-only">{" (Landing dashboard)"}</span>
        </Show>
      </button>
    </li>
  );

  /** Open sidebar: one row per catalog kind. */
  const kindList = () => (
    <ul class="plain">
      <For each={props.catalog}>
        {(k) => (
          <li>
            <button
              type="button"
              class="nav-item"
              aria-current={k.kind === props.catalogCurrent ? "page" : undefined}
              onClick={() => props.onCatalog?.(k.kind)}
            >
              <span class="nav-mono" aria-hidden="true">
                {k.mono}
              </span>
              <span class="nav-label">{k.label}</span>
            </button>
          </li>
        )}
      </For>
    </ul>
  );

  /** Rail: one Catalog entry whose kind list opens beside it. */
  const railCatalog = () => (
    <ul class="plain">
      <li
        onKeyDown={(e) => {
          if (e.key === "Escape" && flyout()) {
            e.stopPropagation();
            closeFlyout(true);
          }
        }}
        onFocusOut={(e) => {
          const next = e.relatedTarget;
          if (flyout() && next instanceof Node && !e.currentTarget.contains(next)) closeFlyout(false);
        }}
      >
        <button
          ref={catalogEntry}
          type="button"
          class="nav-item"
          aria-expanded={!!flyout()}
          aria-controls="rail-catalog"
          aria-current={props.catalogCurrent ? "page" : undefined}
          onClick={(e) => toggleFlyout(e.currentTarget)}
        >
          <span class="nav-mono" aria-hidden="true">
            <CatalogIcon />
          </span>
          <span class="nav-label sr-only">Catalog</span>
        </button>
        <Show when={flyout()}>
          {(f) => (
            <div
              ref={flyoutEl}
              id="rail-catalog"
              class="menu rail-flyout"
              role="group"
              aria-label="Catalog"
              style={{ top: `${f().top}px`, left: `${f().left}px` }}
            >
              <ul class="plain">
                <For each={props.catalog}>
                  {(k) => (
                    <li>
                      <button
                        type="button"
                        class="menu-item"
                        aria-current={k.kind === props.catalogCurrent ? "page" : undefined}
                        onClick={() => {
                          closeFlyout(true);
                          props.onCatalog?.(k.kind);
                        }}
                      >
                        {k.label}
                      </button>
                    </li>
                  )}
                </For>
              </ul>
            </div>
          )}
        </Show>
      </li>
    </ul>
  );

  return (
    <aside
      class="sidebar"
      classList={{ rail: rail() }}
      onMouseOver={showTip}
      onFocusIn={showTip}
      onMouseLeave={() => setTip(undefined)}
      onFocusOut={() => setTip(undefined)}
      // The tooltip is fixed-position: scrolling the rail would leave it beside the wrong item.
      onScroll={() => {
        setTip(undefined);
        setFlyout(undefined);
      }}
    >
      <div class="sidebar-top">
        <p class="brand" data-testid="brand">
          <BrandIcon />
          <span classList={{ "sr-only": rail() }}>{props.title}</span>
        </p>
        <p class="muted nav-source" classList={{ "sr-only": rail() }} data-testid="source" title={props.source.url}>
          <span aria-hidden="true">
            {repoName(props.source.url)} · {props.source.branch}
          </span>
          <span class="sr-only">
            {props.source.url} · {props.source.branch}
          </span>
        </p>
        <button
          type="button"
          class="sidebar-toggle"
          aria-expanded={!rail()}
          aria-label={rail() ? "Expand sidebar" : "Collapse sidebar"}
          // The rail shows its own tooltip; the open sidebar gets a native one with the shortcut.
          title={rail() ? undefined : "Collapse sidebar (⌘\\)"}
          onClick={toggleSidebar}
        >
          <span aria-hidden="true">{rail() ? "»" : "«"}</span>
        </button>
      </div>
      <Show when={!props.neverSynced}>
        <nav class="nav-group" aria-label="Dashboards">
          <Show when={groups().home}>
            {(h) => <ul class="plain">{item(h())}</ul>}
          </Show>
          <h2 class="nav-heading" classList={{ "sr-only": rail() }}>
            Dashboards
          </h2>
          <ul class="plain">
            <For each={groups().platform}>{item}</For>
            <For each={groups().mine}>{item}</For>
            <li>
              <NewDashboardButton class="nav-item" onCreated={props.onCreated} />
            </li>
          </ul>
        </nav>
        <Show when={props.catalog?.length}>
          <nav class="nav-group" aria-label="Catalog">
            <h2 class="nav-heading" classList={{ "sr-only": rail() }}>
              Catalog
            </h2>
            <Show when={rail()} fallback={kindList()}>
              {railCatalog()}
            </Show>
          </nav>
        </Show>
      </Show>
      {props.children}
      <div class="sidebar-foot">
        {/* Always mounted: a live region only announces text that changes inside it. */}
        <p class="muted sync-status" classList={{ "sr-only": rail() }} role="status">
          {props.status}
        </p>
        <Show when={props.source.synced_commit}>
          {(c) => (
            <p class="muted" classList={{ "sr-only": rail() }}>
              <code>{shortCommit(c())}</code>
            </p>
          )}
        </Show>
        <Show when={props.onSync}>
          {(sync) => (
            <button
              type="button"
              classList={{ "nav-item": rail(), "sync-icon": rail() }}
              aria-label={rail() ? (props.syncing ? "Syncing…" : "Sync now") : undefined}
              onClick={() => {
                if (!props.syncing) sync()();
              }}
              // In the rail a disabled button would get no mouse events, so no tooltip: mark it
              // aria-disabled and ignore clicks instead.
              disabled={props.syncing && !rail()}
              aria-disabled={props.syncing && rail() ? "true" : undefined}
            >
              <Show when={rail()} fallback={props.syncing ? "Syncing…" : "Sync now"}>
                <span class="nav-mono" aria-hidden="true">
                  ↻
                </span>
              </Show>
            </button>
          )}
        </Show>
        <button
          type="button"
          class="nav-item"
          aria-current={props.settingsCurrent ? "page" : undefined}
          onClick={props.onSettings}
        >
          <span class="nav-mono" aria-hidden="true">
            ⚙
          </span>
          <span class="nav-label" classList={{ "sr-only": rail() }}>
            Settings
          </span>
        </button>
      </div>
      <Show when={tip()}>
        {(t) => (
          <Portal>
            <div class="rail-tip" role="tooltip" style={{ top: `${t().top}px`, left: `${t().left}px` }}>
              {t().text}
            </div>
          </Portal>
        )}
      </Show>
    </aside>
  );
}
