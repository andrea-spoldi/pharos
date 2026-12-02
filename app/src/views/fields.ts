import type { Column, JsonValue } from "../bindings";

/** Mirrors `pharos_engine::MAX_ROWS`. */
export const MAX_ROWS = 500;

export type Row = { [key in string]: JsonValue };
export type LabelledColumn = { field: string; label: string };

/**
 * The keys of a path: segments split on `.`, and a `[...]` segment is one literal key, dots
 * included (`metadata.annotations[slack.com/channel]`). `undefined` when the path does not parse.
 * Mirrors `pharos_manifest::segments` (shared cases in `testdata/dot-paths.json`).
 */
export function segments(path: string): string[] | undefined {
  if (path === "" || /\s/.test(path)) return undefined;
  const keys: string[] = [];
  let rest = path;
  for (;;) {
    if (rest.startsWith("]")) return undefined;
    if (rest.startsWith("[")) {
      const end = rest.indexOf("]");
      if (end <= 1) return undefined;
      keys.push(rest.slice(1, end));
      rest = rest.slice(end + 1);
      if (rest === "") return keys;
      if (rest.startsWith(".")) rest = rest.slice(1);
      else if (!rest.startsWith("[")) return undefined;
      continue;
    }
    const match = /[.[\]]/.exec(rest);
    const end = match ? match.index : rest.length;
    if (end === 0) return undefined;
    keys.push(rest.slice(0, end));
    rest = rest.slice(end);
    if (rest === "") return keys;
    if (rest.startsWith(".")) rest = rest.slice(1);
  }
}

/** The value at a path such as `metadata.name` or `a[b.c]`; list items by index. */
export function field(row: Row, path: string): JsonValue | undefined {
  const keys = segments(path);
  if (!keys) return undefined;
  let value: JsonValue | undefined = row;
  for (const key of keys) {
    if (value === null || typeof value !== "object") return undefined;
    value = Array.isArray(value) ? value[Number(key)] : value[key];
  }
  return value;
}

export function display(value: JsonValue | undefined): string {
  if (value === null || value === undefined) return "";
  return typeof value === "object" ? JSON.stringify(value) : String(value);
}

/** The manifest's columns, or the first row's keys when it declares none. */
export function columnsFor(columns: Column[] | undefined, rows: Row[]): LabelledColumn[] {
  if (columns?.length) return columns.map((c) => ({ field: c.field, label: c.label ?? c.field }));
  const keys = Object.keys(rows[0] ?? {}).filter((k) => k !== "_source");
  if (rows[0] && "_source" in rows[0]) keys.push("_source");
  return keys.map((k) => ({ field: k, label: k }));
}
