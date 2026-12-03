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
  const [sections, { refetch }] = createResource(
    () => ({ ref: props.entityRef, version: props.version ?? 0 }),
    ({ ref }) => unwrap(commands.entitySections(ref)),
  );
  const shown = () => (sections.latest?.sections ?? []).filter(visible);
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
      <Show when={shown().length > 0}>
        <RefreshContext.Provider value={scheduler}>
          <section class="entity-sections" aria-label="Sections">
            <For each={shown()}>
              {(s, i) => (
                <WidgetFrame
                  placement={s.placement}
                  slot={{ dashboardId: `entity:${props.entityRef}`, path: [i()] }}
                  run={{
                    key: JSON.stringify(["entity", props.entityRef, s.id]),
                    fetch: () => unwrap(commands.runEntitySection(props.entityRef, s.id)),
                  }}
                  flow
                  heading={s.title}
                  section
                  version={props.version ?? 0}
                  onApproved={() => void refetch()}
                />
              )}
            </For>
          </section>
        </RefreshContext.Provider>
      </Show>
    </Show>
  );
}
