import { createEffect, createResource, createSignal, For, on, Show } from "solid-js";
import { commands, type EntityFilter, type EntitySummary } from "../bindings";
import { entityPath, kindLabel, kindNoun, loadFilter, refName, saveFilter } from "../catalog";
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

type SortKey = "name" | "owner" | "type" | "lifecycle";
type Sort = { key: SortKey; dir: 1 | -1 };

const displayName = (e: EntitySummary) => e.title ?? e.name;
const sortValue = (e: EntitySummary, key: SortKey): string | null =>
  key === "name" ? displayName(e) : key === "owner" ? e.owner && refName(e.owner) : e[key];
const byName = (a: EntitySummary, b: EntitySummary) => displayName(a).localeCompare(displayName(b));

/** Sorted by one column; an empty value goes last either way, and ties keep name order. */
function sorted(list: EntitySummary[], sort: Sort): EntitySummary[] {
  return [...list].sort((a, b) => {
    const x = sortValue(a, sort.key);
    const y = sortValue(b, sort.key);
    if (x !== y) {
      if (x === null) return 1;
      if (y === null) return -1;
      const c = x.localeCompare(y) * sort.dir;
      if (c !== 0) return c;
    }
    return byName(a, b);
  });
}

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
  const shown = () => (rows.error ? [] : sorted(rows.latest ?? [], sort()));
  // Only the first load says so; a filter change keeps the previous list until the next arrives.
  const loading = () => !rows.error && !all.error && (rows.latest === undefined || all.latest === undefined);
  const count = () =>
    filtered()
      ? `${shown().length} of ${total()} ${kindNoun(props.kind, total())}`
      : `${total()} ${kindNoun(props.kind, total())}`;
  const [sort, setSort] = createSignal<Sort>({ key: "name", dir: 1 });
  const sortBy = (key: SortKey) => setSort((s) => ({ key, dir: s.key === key ? (-s.dir as 1 | -1) : 1 }));
  const column = (key: SortKey, name: string) => (
    <th aria-sort={sort().key === key ? (sort().dir === 1 ? "ascending" : "descending") : undefined}>
      <button type="button" class="sort" onClick={() => sortBy(key)}>
        {name}
        <span class="sort-mark" aria-hidden="true">
          {sort().key === key ? (sort().dir === 1 ? "↑" : "↓") : ""}
        </span>
      </button>
    </th>
  );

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
        <Show when={!loading() && !all.error}>
          <p class="muted">{count()}</p>
        </Show>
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
      <Show when={loading()}>
        <p class="muted" role="status">
          Loading {kindNoun(props.kind, 2)}…
        </p>
      </Show>
      <Show
        when={shown().length > 0}
        fallback={
          <Show when={rows.state === "ready" && all.state === "ready"}>
            <div class="notice">
              <Show
                when={total() > 0}
                fallback={<p>There are no {kindNoun(props.kind, 2)} in the catalog of the last applied sync.</p>}
              >
                <p>No {kindNoun(props.kind, 2)} match these filters.</p>
              </Show>
            </div>
          </Show>
        }
      >
        <div class="card table-scroll">
          <table>
            <thead>
              <tr>
                {column("name", "Name")}
                {column("owner", "Owner")}
                {column("type", "Type")}
                {column("lifecycle", "Lifecycle")}
                <th>Description</th>
              </tr>
            </thead>
            <tbody>
              <For each={shown()}>
                {(e) => (
                  <tr>
                    <td>
                      <a href={`#${entityPath(e.ref)}`}>{displayName(e)}</a>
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
