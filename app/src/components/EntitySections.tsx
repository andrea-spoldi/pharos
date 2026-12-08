import { For, onCleanup, Show } from "solid-js";
import { commands, type EntitySectionView } from "../bindings";
import { isAvailable, rowFill, type SectionsData } from "../entitySections";
import { unwrap } from "../ipc";
import { createRefreshScheduler, RefreshContext } from "../refresh";
import { WidgetFrame } from "./WidgetFrame";

/** On, and nothing it needs is missing on this entity (the engine decides both). */
const visible = (s: EntitySectionView) => s.enabled && isAvailable(s);

/**
 * The platform team's sections for one entity (T-036c), below the baseline: the cards dashboards
 * use, laid out by width on 12 columns. Runs name only (entity, section id); the engine re-checks
 * everything. Reloaded after each applied sync, with its own refresh scheduler.
 */
export function EntitySections(props: { data: SectionsData; version?: number; onCustomize?: () => void }) {
  const scheduler = createRefreshScheduler();
  onCleanup(scheduler.dispose);
  // The list carries the ref it was loaded for: cards run for that ref only, so moving to another
  // entity never runs the old sections for the new one, and nothing shows until its list arrives.
  const loaded = () => props.data.loaded();
  const error = () => props.data.error() as { message?: string } | undefined;
  const byId = () => new Map((loaded()?.view.sections ?? []).filter(visible).map((s) => [s.id, s]));
  // Keyed by section id (a string), not by object: a reload hands back new objects, which must
  // neither remount a card nor run it twice (Dashboards uses <Index> for the same reason).
  const ids = () => [...byId().keys()];
  // Spans for the cards shown, in order: a card that can't share its row with the next stretches.
  const spans = () => rowFill([...byId().values()].map((s) => s.width));
  // A loaded page with nothing optional showing says so, with a way to change it (T-037d).
  const baselineOnly = () => {
    const l = loaded();
    return !!l && l.view.page !== null && ids().length === 0;
  };
  return (
    <Show
      when={!error()}
      fallback={
        <div class="notice danger" role="alert">
          <strong>Could not load this page's sections.</strong>
          <details>
            <summary>Details</summary>
            <pre>{String(error()?.message ?? error())}</pre>
          </details>
        </div>
      }
    >
      <Show when={ids().length > 0}>
        <RefreshContext.Provider value={scheduler}>
          <section class="entity-sections" aria-label="Sections">
            <For each={ids()}>
              {(id, i) => {
                const ref = loaded()!.ref;
                const s = () => byId().get(id)!;
                return (
                  <Show when={byId().get(id)}>
                    <WidgetFrame
                      placement={s().placement}
                      slot={{ dashboardId: `entity:${ref}`, path: [i()] }}
                      run={{
                        key: JSON.stringify(["entity", ref, id]),
                        fetch: () => unwrap(commands.runEntitySection(ref, id)),
                      }}
                      flow
                      span={spans()[i()]}
                      heading={s().title}
                      tag={s().group ?? undefined}
                      section
                      version={props.version ?? 0}
                      onApproved={props.data.refetch}
                    />
                  </Show>
                );
              }}
            </For>
          </section>
        </RefreshContext.Provider>
      </Show>
      <Show when={baselineOnly()}>
        <p class="empty-hint">
          Only the baseline is shown. Nothing else runs for this component.
          <button type="button" onClick={() => props.onCustomize?.()}>
            Customize
          </button>
        </p>
      </Show>
    </Show>
  );
}
