import { createResource, For, onCleanup, Show } from "solid-js";
import { commands, type EntitySectionView } from "../bindings";
import { unwrap } from "../ipc";
import { createRefreshScheduler, RefreshContext } from "../refresh";
import { WidgetFrame } from "./WidgetFrame";

/** On, and nothing it needs is missing on this entity (the engine decides both). */
const visible = (s: EntitySectionView) => s.enabled && s.missing_annotations.length === 0 && s.missing_fields.length === 0;

/**
 * The platform team's sections for one entity (T-036c), below the baseline: the cards dashboards
 * use, laid out by width on 12 columns. Runs name only (entity, section id); the engine re-checks
 * everything. Reloaded after each applied sync, with its own refresh scheduler.
 */
export function EntitySections(props: { entityRef: string; version?: number }) {
  const scheduler = createRefreshScheduler();
  onCleanup(scheduler.dispose);
  // The list carries the ref it was loaded for: cards run for that ref only, so moving to another
  // entity never runs the old sections for the new one, and nothing shows until its list arrives.
  const [sections, { refetch }] = createResource(
    () => ({ ref: props.entityRef, version: props.version ?? 0 }),
    async ({ ref }) => ({ ref, view: await unwrap(commands.entitySections(ref)) }),
  );
  const loaded = () => {
    const s = sections.latest;
    return s && s.ref === props.entityRef ? s : undefined;
  };
  const byId = () => new Map((loaded()?.view.sections ?? []).filter(visible).map((s) => [s.id, s]));
  // Keyed by section id (a string), not by object: a reload hands back new objects, which must
  // neither remount a card nor run it twice (Dashboards uses <Index> for the same reason).
  const ids = () => [...byId().keys()];
  return (
    <Show
      when={!sections.error}
      fallback={
        <div class="notice danger" role="alert">
          <strong>Could not load this page's sections.</strong>
          <details>
            <summary>Details</summary>
            <pre>{String(sections.error?.message ?? sections.error)}</pre>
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
                      heading={s().title}
                      section
                      version={props.version ?? 0}
                      onApproved={() => void refetch()}
                    />
                  </Show>
                );
              }}
            </For>
          </section>
        </RefreshContext.Provider>
      </Show>
    </Show>
  );
}
