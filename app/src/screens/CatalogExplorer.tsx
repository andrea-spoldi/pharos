import { createEffect, createResource, createSignal, For, on, Show } from "solid-js";
import { commands, type EntityFilter, type EntitySummary } from "../bindings";
import { entityPath, kindLabel, loadFilter, refName, saveFilter } from "../catalog";
import { unwrap } from "../ipc";
import { LoadError, type Recovery } from "../components/LoadError";

type Field = "owner" | "lifecycle" | "type" | "tag";

/** Distinct values of a field across the kind's entities, sorted, for a filter's options. */
function values(list: EntitySummary[], field: Field): string[] {
  const out = new Set<string>();
  for (const e of list) {
    if (field === "tag") e.tags.forEach((t) => out.add(t));
    else {
      const v = e[field];
      if (v) out.add(v);
    }
  }
  return [...out].sort();
}

const dash = (v: string | null) => v ?? "—";

/**
 * One kind's entities, filtered through `list_entities` (the engine's filter semantics are the
 * only ones). Filters are kept per kind on this device.
 */
export function CatalogExplorer(props: { kind: string; version?: number; recovery?: Recovery }) {
  const [filter, setFilter] = createSignal<EntityFilter>(loadFilter(props.kind));
  createEffect(on(() => props.kind, (kind) => setFilter(loadFilter(kind)), { defer: true }));

  // `version` changes after each applied sync, so an open explorer never shows a stale snapshot.
  const [all] = createResource(
    () => ({ kind: props.kind, version: props.version }),
    ({ kind }) => unwrap(commands.listEntities({ kind })),
  );
  const [rows] = createResource(
    () => ({ filter: { ...filter(), kind: props.kind }, version: props.version }),
    ({ filter: f }) => unwrap(commands.listEntities(f)),
  );

  const update = (field: keyof EntityFilter, value: string) => {
    const next: EntityFilter = { ...filter() };
    if (value) next[field] = value;
    else delete next[field];
    setFilter(next);
    saveFilter(props.kind, next);
  };
  const clear = () => {
    setFilter({});
    saveFilter(props.kind, {});
  };
  const filtered = () => Object.keys(filter()).length > 0;
  const label = () => kindLabel(props.kind);
  // `latest` throws on an errored resource; the error shows once, below the filters.
  const total = () => (all.error ? 0 : (all.latest?.length ?? 0));
  const shown = () => (rows.error ? [] : (rows.latest ?? []));

  const select = (field: Field, name: string, text: (v: string) => string = (v) => v) => (
    <label>
      {name}
      <select onChange={(e) => update(field, e.currentTarget.value)}>
        <option value="" selected={!filter()[field]}>
          Any
        </option>
        {/* `selected` per option: the options arrive after the saved value, which a select's `value` would lose. */}
        <For each={all.error ? [] : values(all.latest ?? [], field)}>
          {(v) => (
            <option value={v} selected={filter()[field] === v}>
              {text(v)}
            </option>
          )}
        </For>
      </select>
    </label>
  );

  return (
    <section class="stack catalog-explorer" data-testid="catalog-explorer" aria-labelledby="explorer-title">
      <header class="page-head row">
        <h1 id="explorer-title">{label()}</h1>
        <p class="muted">{filtered() ? `${shown().length} of ${total()}` : String(total())}</p>
      </header>
      <div class="filter-bar">
        <label class="filter-search">
          Search
          <input
            type="search"
            value={filter().query ?? ""}
            onInput={(e) => update("query", e.currentTarget.value)}
          />
        </label>
        {select("owner", "Owner", refName)}
        {select("lifecycle", "Lifecycle")}
        {select("type", "Type")}
        {select("tag", "Tag")}
        {/* Always reachable while filtering: a saved value that no longer exists shows as "Any". */}
        <Show when={filtered()}>
          <button type="button" onClick={clear}>
            Clear filters
          </button>
        </Show>
      </div>
      <Show when={rows.error ?? all.error}>
        {(e) => <LoadError title="Could not read the catalog." error={e()} recovery={props.recovery} />}
      </Show>
      <Show
        when={shown().length > 0}
        fallback={
          <Show when={rows.state === "ready" && filtered()}>
            <div class="notice">
              <p>No {label().toLowerCase()} match these filters.</p>
            </div>
          </Show>
        }
      >
        <div class="card table-scroll">
          <table>
            <thead>
              <tr>
                <th>Name</th>
                <th>Owner</th>
                <th>Type</th>
                <th>Lifecycle</th>
                <th>Description</th>
              </tr>
            </thead>
            <tbody>
              <For each={shown()}>
                {(e) => (
                  <tr>
                    <td>
                      <a href={`#${entityPath(e.ref)}`}>{e.title ?? e.name}</a>
                    </td>
                    <td>
                      <Show when={e.owner} fallback="—">
                        {(o) => <a href={`#${entityPath(o())}`}>{refName(o())}</a>}
                      </Show>
                    </td>
                    <td>{dash(e.type)}</td>
                    <td>{dash(e.lifecycle)}</td>
                    <td class="muted">{dash(e.description)}</td>
                  </tr>
                )}
              </For>
            </tbody>
          </table>
        </div>
      </Show>
    </section>
  );
}
