import { useLocation, useNavigate, useParams } from "@solidjs/router";
import { createEffect, createResource, createSignal, Match, on, onCleanup, onMount, Show, Switch } from "solid-js";
import { commands, type DashboardView, type RepoSource, type SyncPlan } from "../bindings";
import { type IpcError, toIpcError, unwrap } from "../ipc";
import { NarrowBar } from "../components/NarrowBar";
import { Sidebar } from "../components/Sidebar";
import { ChangeLine, hasAnyCapability, shortCommit, SyncReview } from "../components/SyncReview";
import { sidebarMode } from "../sidebar";
import { narrow } from "../viewport";
import { Dashboards, safeDecode } from "./Dashboards";
import { Settings } from "./Settings";
import { AboutYou } from "../components/AboutYou";
import { entityPath, kindsPresent, refFromParams, refKind } from "../catalog";
import { CommandPalette } from "../components/CommandPalette";
import { NewDashboardDialog } from "../components/DashboardEditor";
import { ACTION_LABELS, type ActionId, loadRecent, type PaletteItem, pushRecent } from "../palette";
import { shortcutBlocked } from "../shortcuts";
import { toggleSidebar } from "../sidebar";
import { setTheme } from "../theme";
import { CatalogExplorer } from "./CatalogExplorer";
import { EntityPage } from "./EntityPage";
import type { Recovery } from "../components/LoadError";

const errorCount = (plan: SyncPlan) => plan.diagnostics.filter((d) => d.severity === "error").length;

/** Widgets whose capability change has anything in `side`. */
const withCaps = (plan: SyncPlan, side: "added" | "removed") =>
  Object.entries(plan.capability_changes)
    .filter(([, change]) => hasAnyCapability(change[side]))
    .map(([name]) => name);

/** Mirrors `SyncPlan::is_up_to_date` in the engine. */
const isUpToDate = (plan: SyncPlan) =>
  plan.from_commit === plan.to_commit &&
  !plan.platform_changed &&
  !plan.needs_consent &&
  !plan.skipped.length &&
  [plan.widgets, plan.dashboards, plan.catalog, plan.entity_pages].every((c) => !c.added.length && !c.changed.length && !c.removed.length);

/**
 * Connected state. Syncs on launch and on demand (D-004), never blocking the widget list.
 * A plan with unchanged capabilities and no lint errors is applied without asking and
 * reported as a changelog (restart-plan §3); anything else is reviewed first.
 * The sidebar names the platform (`pharos.yaml` title, else name, else "Pharos") and carries the sync status, Sync now and Settings.
 * Owns the dashboard list, shared by the sidebar and the dashboard screen: one resource, one refetch.
 */
export function Home(props: {
  source: RepoSource;
  onSynced: () => void;
  onDisconnected: (prev: { url: string; branch: string }) => void;
}) {
  const location = useLocation();
  const navigate = useNavigate();
  const params = useParams<{ id?: string; kind?: string; namespace?: string; name?: string }>();
  const onSettings = () => location.pathname === "/settings";
  const onExplorer = () => location.pathname.startsWith("/catalog/");
  const onEntity = () => location.pathname.startsWith("/e/");
  const entityRef = () => refFromParams(params.kind ?? "", params.namespace ?? "", params.name ?? "");
  // The kind whose explorer or entity page is open, for the sidebar's current item.
  const catalogCurrent = () => (onExplorer() ? safeDecode(params.kind ?? "") : onEntity() ? refKind(entityRef()) : undefined);
  const openCatalog = (kind: string) => navigate(`/catalog/${encodeURIComponent(kind)}`);
  const [plan, setPlan] = createSignal<SyncPlan | null>(null);
  const [busy, setBusy] = createSignal<string | null>(null);
  const [error, setError] = createSignal<IpcError>();
  // Result of the last sync: the applied plan (changelog), or that nothing changed.
  const [changelog, setChangelog] = createSignal<SyncPlan | null>(null);
  // Whether the changelog's plan was applied with approval; if not, widgets with new permissions wait.
  const [changelogApproved, setChangelogApproved] = createSignal(false);
  const [upToDate, setUpToDate] = createSignal(false);
  // The one-time "About you" step after the first apply.
  const [aboutYou, setAboutYou] = createSignal(false);
  const [widgetsVersion, setWidgetsVersion] = createSignal(0);
  const neverSynced = () => props.source.synced_commit == null;
  const [platform] = createResource(
    () => widgetsVersion(),
    () => unwrap(commands.getPlatform()).catch(() => null),
  );
  const title = () => platform.latest?.metadata.title ?? platform.latest?.metadata.name ?? "Pharos";
  const inputLabel = (key: string) => platform.latest?.spec.inputs?.[key]?.label;
  const [dashboards, { refetch: refetchDashboards }] = createResource(
    () => widgetsVersion(),
    () => unwrap(commands.listDashboards()),
  );
  // Kinds for the sidebar's Catalog group; a failed read just hides the group.
  const [entities] = createResource(
    () => widgetsVersion(),
    async () => {
      try {
        return await unwrap(commands.listEntities({}));
      } catch {
        return [];
      }
    },
  );
  const catalogKinds = () => kindsPresent(entities.latest ?? []);
  const dashboardList = () => (dashboards.error ? [] : (dashboards.latest ?? []));
  // The engine puts the landing dashboard first; computed once, for the sidebar and the page header.
  const landingId = () => dashboardList()[0]?.id;
  const openDashboard = (id: string) => navigate(`/d/${encodeURIComponent(id)}`);

  // Command palette (T-012): Cmd/Ctrl+K; searches what Home already loaded, plus the user's team.
  const [paletteOpen, setPaletteOpen] = createSignal(false);
  const [newDashboard, setNewDashboard] = createSignal(false);
  const [team] = createResource(
    () => widgetsVersion(),
    // No team (or a failed read) only drops the "yours" marker.
    async () => {
      try {
        return await unwrap(commands.myTeam());
      } catch {
        return null;
      }
    },
  );
  const [recent, setRecent] = createSignal(loadRecent(props.source.url));
  createEffect(
    on(
      () => (onEntity() && !neverSynced() ? entityRef() : undefined),
      (ref) => {
        if (ref) setRecent(pushRecent(props.source.url, ref));
      },
    ),
  );
  const paletteItems = (): PaletteItem[] => {
    const myTeam = team.latest ?? null;
    const actions = (Object.keys(ACTION_LABELS) as ActionId[])
      .filter((id) => id !== "sync" || (!neverSynced() && !plan() && !busy()))
      .map((id): PaletteItem => ({ type: "action", id, label: ACTION_LABELS[id] }));
    return [
      ...(entities.latest ?? []).map(
        (e): PaletteItem => ({
          type: "entity",
          ref: e.ref,
          kind: e.kind,
          name: e.name,
          title: e.title,
          mine: !!myTeam && e.owner === myTeam,
        }),
      ),
      ...dashboardList().map(
        (d): PaletteItem => ({ type: "dashboard", id: d.id, label: d.metadata.title ?? d.metadata.name }),
      ),
      ...actions,
    ];
  };
  const pick = (item: PaletteItem) => {
    if (item.type === "entity") return navigate(entityPath(item.ref));
    if (item.type === "dashboard") return openDashboard(item.id);
    switch (item.id) {
      case "sync":
        return void sync();
      case "refresh":
        return setWidgetsVersion((v) => v + 1);
      case "new-dashboard":
        return setNewDashboard(true);
      case "settings":
        return navigate("/settings");
      case "toggle-sidebar":
        return toggleSidebar();
      case "theme-light":
        return setTheme("light");
      case "theme-dark":
        return setTheme("dark");
      case "theme-system":
        return setTheme("system");
    }
  };
  onMount(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k" && !shortcutBlocked(e)) {
        e.preventDefault();
        setPaletteOpen(true);
      }
    };
    document.addEventListener("keydown", onKey);
    onCleanup(() => document.removeEventListener("keydown", onKey));
  });
  // A new dashboard is opened once it is listed, else the unknown-id fallback would bounce to the first.
  const onCreated = async (view: DashboardView) => {
    await refetchDashboards();
    openDashboard(view.id);
  };

  // Sync progress or result, shown in the sidebar's always-mounted live region.
  const status = () => busy() ?? (upToDate() ? <span data-testid="up-to-date">Already up to date.</span> : null);

  const run = async (label: string, step: () => Promise<void>) => {
    setBusy(label);
    setError(undefined);
    setChangelog(null);
    setUpToDate(false);
    try {
      await step();
    } catch (err) {
      setError(toIpcError(err));
    } finally {
      setBusy(null);
    }
  };

  const applied = async (p: SyncPlan, approve: boolean, first: boolean) => {
    if (first) {
      // Settled before onSynced() so the empty state never flashes between review and the step.
      try {
        const s = await unwrap(commands.getSettings());
        setAboutYou(s.inputs.length > 0 || s.secrets.length > 0);
      } catch {
        // Nothing to ask is better than a blocked landing; Settings still has the fields.
      }
    }
    setPlan(null);
    setChangelog(p);
    setChangelogApproved(approve);
    setWidgetsVersion((v) => v + 1);
    props.onSynced();
  };

  const sync = () =>
    run("Fetching and checking the repo…", async () => {
      const next = await unwrap(commands.planSync());
      if (neverSynced() || next.needs_consent || errorCount(next) > 0) {
        setPlan(next);
      } else if (isUpToDate(next)) {
        await unwrap(commands.discardSync());
        setUpToDate(true);
        // Nothing to apply, but Sync now still re-runs every widget (D-032), which also resets
        // each one's refresh timer (D-043).
        setWidgetsVersion((v) => v + 1);
      } else {
        await unwrap(commands.applySync(false));
        await applied(next, false, neverSynced());
      }
    });

  const apply = (approve: boolean) => {
    const p = plan();
    if (!p) return;
    const first = neverSynced();
    return run("Applying…", async () => {
      await unwrap(commands.applySync(approve));
      await applied(p, approve, first);
    });
  };

  const discard = () =>
    run("Discarding…", async () => {
      await unwrap(commands.discardSync());
      setPlan(null);
    });

  /** The next step a catalog read error offers (T-044): the sidebar's own Sync now, and Settings. */
  const recovery = (): Recovery => ({
    onSync: !neverSynced() && !plan() ? sync : undefined,
    syncing: !!busy(),
    onSettings: () => navigate("/settings"),
  });

  onMount(async () => {
    try {
      const pending = await unwrap(commands.pendingSync());
      if (pending) return setPlan(pending);
    } catch (err) {
      return setError(toIpcError(err));
    }
    await sync();
  });

  return (
    <div class="app-shell" classList={{ rail: sidebarMode() === "rail" }}>
      <CommandPalette
        open={paletteOpen()}
        onClose={() => setPaletteOpen(false)}
        items={paletteItems()}
        recent={recent()}
        onPick={pick}
      />
      <NewDashboardDialog open={newDashboard()} onClose={() => setNewDashboard(false)} onCreated={onCreated} />
      <Show
        when={!narrow()}
        fallback={
          <NarrowBar
            dashboards={dashboardList()}
            current={params.id === undefined ? undefined : safeDecode(params.id)}
            landing={landingId()}
            onOpen={openDashboard}
            onCreated={onCreated}
            title={title()}
            status={status()}
            onSync={!neverSynced() && !plan() ? sync : undefined}
            syncing={!!busy()}
            onSettings={() => navigate("/settings")}
            settingsCurrent={onSettings()}
            catalog={catalogKinds()}
            catalogCurrent={catalogCurrent()}
            onCatalog={openCatalog}
          />
        }
      >
        <Sidebar
          dashboards={dashboardList()}
          current={params.id === undefined ? undefined : safeDecode(params.id)}
          landing={landingId()}
          onOpen={openDashboard}
          onCreated={onCreated}
          title={title()}
          source={props.source}
          status={status()}
          onSync={!neverSynced() && !plan() ? sync : undefined}
          syncing={!!busy()}
          onSettings={() => navigate("/settings")}
          settingsCurrent={onSettings()}
          neverSynced={neverSynced()}
          catalog={catalogKinds()}
          catalogCurrent={catalogCurrent()}
          onCatalog={openCatalog}
        />
      </Show>
      <main class="main">
        <Show when={changelog()}>
          {(p) => (
            <div class="notice" role="status" data-testid="changelog">
              <strong>
                Synced to <code>{shortCommit(p().to_commit)}</code>
              </strong>
              <ul class="plain changelog">
                <ChangeLine label="Widgets" changes={p().widgets} />
                <ChangeLine label="Dashboards" changes={p().dashboards} />
                <ChangeLine label="Catalog" changes={p().catalog} />
                <ChangeLine label="Entity pages" changes={p().entity_pages} />
                <Show when={p().platform_changed}>
                  <li>
                    <strong>Platform settings</strong> changed
                  </li>
                </Show>
                <Show when={withCaps(p(), "removed").length > 0}>
                  <li>
                    <strong>Permissions removed:</strong> {withCaps(p(), "removed").join(", ")}
                  </li>
                </Show>
                <Show when={!changelogApproved() && withCaps(p(), "added").length > 0}>
                  <li>
                    <strong>Waiting for approval:</strong> {withCaps(p(), "added").join(", ")}
                  </li>
                </Show>
                <Show when={p().skipped.length > 0}>
                  <li>
                    <strong>Not asked yet:</strong> {p().skipped.join(", ")} (used only by entity sections you haven't
                    turned on)
                  </li>
                </Show>
              </ul>
              <button type="button" class="link" onClick={() => setChangelog(null)}>
                Dismiss
              </button>
            </div>
          )}
        </Show>

        <Show when={error()}>
          {(err) => (
            <div class="notice danger" role="alert">
              <strong>{err().kind === "stalePlan" ? "The repo changed since this review" : "Sync failed"}</strong>
              <pre>{err().message}</pre>
              <button type="button" onClick={sync} disabled={!!busy()}>
                {err().kind === "stalePlan" ? "Review again" : "Try again"}
              </button>
            </div>
          )}
        </Show>

        <Switch>
          <Match when={plan()}>
            {(p) => (
              <SyncReview
                plan={p()}
                firstSync={neverSynced()}
                busy={!!busy()}
                onApply={apply}
                onDiscard={discard}
                onReview={sync}
              />
            )}
          </Match>
          <Match when={onSettings()}>
            <Settings
              source={props.source}
              onChanged={() => setWidgetsVersion((v) => v + 1)}
              onDisconnected={props.onDisconnected}
            />
          </Match>
          <Match when={onExplorer() && !neverSynced()}>
            <CatalogExplorer kind={safeDecode(params.kind ?? "")} version={widgetsVersion()} recovery={recovery()} />
          </Match>
          <Match when={onEntity() && !neverSynced()}>
            <EntityPage entityRef={entityRef()} version={widgetsVersion()} recovery={recovery()} />
          </Match>
          <Match when={aboutYou()}>
            <AboutYou
              onContinue={() => {
                setAboutYou(false);
                setWidgetsVersion((v) => v + 1);
              }}
            />
          </Match>
          <Match when={!neverSynced()}>
            <Dashboards
              dashboards={dashboards}
              refetch={refetchDashboards}
              landing={landingId()}
              onCreated={onCreated}
              version={widgetsVersion()}
              inputLabel={inputLabel}
            />
          </Match>
          <Match when={!busy() && !error()}>
            <header class="page-head">
              <h1>{title()}</h1>
            </header>
            <div class="notice">
              <p>Nothing from the platform repo is applied yet.</p>
              <button type="button" class="primary" onClick={sync}>
                Review the repo
              </button>
            </div>
          </Match>
        </Switch>
      </main>
    </div>
  );
}
