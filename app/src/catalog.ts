import type { EntityFilter, EntitySummary } from "./bindings";

/** Catalog kinds in sidebar order. Users have no explorer: they are reached from group pages. */
export const CATALOG_KINDS: { kind: string; label: string; mono: string }[] = [
  { kind: "component", label: "Components", mono: "C" },
  { kind: "api", label: "APIs", mono: "A" },
  { kind: "system", label: "Systems", mono: "S" },
  { kind: "domain", label: "Domains", mono: "D" },
  { kind: "resource", label: "Resources", mono: "R" },
  { kind: "group", label: "Teams", mono: "T" },
];

const NOUNS: Record<string, [one: string, many: string]> = {
  component: ["component", "components"],
  api: ["API", "APIs"],
  system: ["system", "systems"],
  domain: ["domain", "domains"],
  resource: ["resource", "resources"],
  group: ["team", "teams"],
  user: ["user", "users"],
};

export type CatalogKind = (typeof CATALOG_KINDS)[number] & { count: number };

/** The plural label of a kind: a listed kind's, "Users" for users, else the kind itself. */
export function kindLabel(kind: string): string {
  if (kind === "user") return "Users";
  return CATALOG_KINDS.find((k) => k.kind === kind)?.label ?? kind;
}

/** A kind's noun in running text, singular for one: "1 API", "3 components". */
export function kindNoun(kind: string, count: number): string {
  const n = NOUNS[kind];
  return n ? n[count === 1 ? 0 : 1] : kind;
}

/** Listed kinds that have at least one entity, in sidebar order, with their counts. */
export function kindsPresent(list: EntitySummary[]): CatalogKind[] {
  return CATALOG_KINDS.map((k) => ({ ...k, count: list.filter((e) => e.kind === k.kind).length })).filter(
    (k) => k.count > 0,
  );
}

/** The kind of a `kind:namespace/name` reference. */
export const refKind = (ref: string) => ref.slice(0, ref.indexOf(":"));

/** The name of a `kind:namespace/name` reference. */
export const refName = (ref: string) => ref.slice(ref.lastIndexOf("/") + 1);

/** The route of an entity page; refs are always the engine's full `kind:namespace/name`. */
export function entityPath(ref: string): string {
  const kind = refKind(ref);
  const rest = ref.slice(kind.length + 1);
  const slash = rest.indexOf("/");
  const [namespace, name] = [rest.slice(0, slash), rest.slice(slash + 1)];
  return `/e/${[kind, namespace, name].map(encodeURIComponent).join("/")}`;
}

const decode = (s: string) => {
  try {
    return decodeURIComponent(s);
  } catch {
    // Left as typed; the engine answers BadRef for anything that is not a reference.
    return s;
  }
};

/** The reference an entity route names. */
export function refFromParams(kind: string, namespace: string, name: string): string {
  return `${decode(kind)}:${decode(namespace)}/${decode(name)}`;
}

const FILTER_FIELDS = ["owner", "lifecycle", "type", "tag", "query"] as const;
const filterKey = (kind: string) => `pharos.catalog.filter.${kind}`;

/** The explorer filter saved for a kind; `{}` when none is saved or storage is unusable. */
export function loadFilter(kind: string): EntityFilter {
  try {
    const raw: unknown = JSON.parse(localStorage.getItem(filterKey(kind)) ?? "{}");
    if (!raw || typeof raw !== "object" || Array.isArray(raw)) return {};
    const out: EntityFilter = {};
    for (const f of FILTER_FIELDS) {
      const v = (raw as Record<string, unknown>)[f];
      if (typeof v === "string" && v) out[f] = v;
    }
    return out;
  } catch {
    return {};
  }
}

/** Saves the explorer filter for a kind (per device, like the theme). The kind itself is never stored. */
export function saveFilter(kind: string, filter: EntityFilter): void {
  const out: Record<string, string> = {};
  for (const f of FILTER_FIELDS) {
    const v = filter[f];
    if (v) out[f] = v;
  }
  try {
    localStorage.setItem(filterKey(kind), JSON.stringify(out));
  } catch {
    // A filter that is not saved still applies on this page.
  }
}
