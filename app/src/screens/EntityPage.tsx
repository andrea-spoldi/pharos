import { createEffect, createResource, createSignal, For, type JSX, Match, Show, Switch } from "solid-js";
import { commands, type EntityDetail, type EntityRelation, type EntitySections as SectionsView } from "../bindings";
import { CATALOG_KINDS, entityPath, kindLabel, refKind, refName } from "../catalog";
import { IpcError, unwrap } from "../ipc";
import { EntitySections } from "../components/EntitySections";
import { LoadError, type Recovery } from "../components/LoadError";
import { CustomizePanel } from "../components/CustomizePanel";
import { createEntitySections, onCount } from "../entitySections";

/** A kind as Backstage spells it in documents. */
const KIND_NAMES: Record<string, string> = {
  component: "Component",
  api: "API",
  system: "System",
  domain: "Domain",
  resource: "Resource",
  group: "Group",
  user: "User",
};

/** Relation lists on the Ownership & relations card, in order. */
const RELATION_LISTS: { label: string; types: string[] }[] = [
  { label: "Depends on", types: ["dependsOn"] },
  { label: "Provides", types: ["providesApi"] },
  { label: "Consumes", types: ["consumesApi"] },
  { label: "Used by", types: ["dependencyOf", "apiConsumedBy"] },
  { label: "Provided by", types: ["apiProvidedBy"] },
  { label: "Part of", types: ["partOf"] },
  { label: "Has part", types: ["hasPart"] },
  { label: "Member of", types: ["memberOf"] },
];

type Doc = { spec?: { domain?: unknown; profile?: { displayName?: unknown; email?: unknown } } };
const text = (v: unknown) => (typeof v === "string" && v ? v : undefined);
const doc = (d: EntityDetail) => (d.document ?? {}) as Doc;
/** A team's or person's profile name first (spec), then the title, then the name. */
const displayName = (d: EntityDetail) =>
  text(doc(d).spec?.profile?.displayName) ?? d.summary.title ?? d.summary.name;

const of = (d: EntityDetail, ...types: string[]) => d.relations.filter((r) => types.includes(r.type));

/** A relation target: a link to its page, or muted text when it is not in the catalog. */
function Target(props: { rel: EntityRelation }) {
  return (
    <Show
      when={props.rel.resolved}
      fallback={
        <span class="muted unresolved">
          {refName(props.rel.target)} <small>not in catalog</small>
        </span>
      }
    >
      <a href={`#${entityPath(props.rel.target)}`}>{props.rel.target_title ?? refName(props.rel.target)}</a>
    </Show>
  );
}

/** A reference named by the entity (owner, system): its relation when there is one, for the title. */
function RefLink(props: { entity: EntityDetail; target: string }) {
  const rel = () =>
    props.entity.relations.find((r) => r.target === props.target) ?? {
      type: "",
      target: props.target,
      target_kind: refKind(props.target),
      target_title: null,
      resolved: true,
    };
  return <Target rel={rel()} />;
}

function Card(props: { id: string; title: string; class?: string; tag?: string; children: JSX.Element }) {
  return (
    <section class={`card entity-card ${props.class ?? ""}`} aria-labelledby={props.id}>
      <div class="entity-card-head">
        <h2 id={props.id}>{props.title}</h2>
        <Show when={props.tag}>{(t) => <span class="baseline-tag">{t()}</span>}</Show>
      </div>
      {props.children}
    </section>
  );
}

/** `label: value` rows; rows without a value are left out. */
function Fields(props: { rows: [string, JSX.Element | undefined | null | false][] }) {
  return (
    <dl class="fields">
      <For each={props.rows.filter(([, v]) => v != null && v !== false && v !== "")}>
        {([label, value]) => (
          <>
            <dt>{label}</dt>
            <dd>{value}</dd>
          </>
        )}
      </For>
    </dl>
  );
}

function Chips(props: { values: string[] }) {
  return (
    <span class="chips">
      <For each={props.values}>{(t) => <span class="chip">{t}</span>}</For>
    </span>
  );
}

function OwnerCard(props: { entity: EntityDetail; owner: string; version?: number }) {
  const [group] = createResource(
    () => ({ ref: props.owner, version: props.version }),
    async ({ ref }) => {
      try {
        return await unwrap(commands.getEntity(ref));
      } catch {
        return null;
      }
    },
  );
  return (
    <div class="owner-card" data-testid="owner-card">
      <Show when={group.state === "ready"}>
        <Show
          when={group()}
          fallback={
            <span class="muted unresolved">
              {props.owner} <small>not in catalog</small>
            </span>
          }
        >
          {(g) => (
            <>
              <a class="owner-name" href={`#${entityPath(g().summary.ref)}`}>
                {displayName(g())}
              </a>
              <Fields
                rows={[
                  ["Slack", g().annotations["slack.com/channel"] && <code>{g().annotations["slack.com/channel"]}</code>],
                  ["On-call", g().annotations["pharos.io/oncall"] && <code>{g().annotations["pharos.io/oncall"]}</code>],
                ]}
              />
            </>
          )}
        </Show>
      </Show>
    </div>
  );
}

function RelationLists(props: { entity: EntityDetail }) {
  const lists = () =>
    RELATION_LISTS.map((l) => ({ ...l, rels: of(props.entity, ...l.types) })).filter((l) => l.rels.length > 0);
  return (
    <dl class="relations">
      <For each={lists()}>
        {(l) => (
          <>
            <dt>{l.label}</dt>
            <dd>
              <ul class="plain">
                <For each={l.rels}>
                  {(r) => (
                    <li>
                      <Target rel={r} />
                    </li>
                  )}
                </For>
              </ul>
            </dd>
          </>
        )}
      </For>
    </dl>
  );
}

/** Which saved view the page shows, for the Customize button's tooltip. */
export function scopeTooltip(view: SectionsView, name: string): string {
  if (view.has_override) return `Showing your view for ${name} only`;
  if (view.mine === true) return "Your team owns this: showing your view for your team's components";
  if (view.mine === false) return "Owned by another team: showing your view for other teams' components";
  return "Showing your view for all components";
}

function Header(props: {
  entity: EntityDetail;
  sections?: SectionsView;
  open: boolean;
  onToggle: () => void;
  buttonRef: (el: HTMLButtonElement) => void;
}) {
  const s = () => props.entity.summary;
  const [linkFailed, setLinkFailed] = createSignal(false);
  const open = async (index: number) => {
    setLinkFailed(false);
    try {
      setLinkFailed(!(await unwrap(commands.openEntityLink(s().ref, index))));
    } catch {
      setLinkFailed(true);
    }
  };
  const kindChip = () => [KIND_NAMES[s().kind] ?? s().kind, s().type].filter(Boolean).join(" · ");
  return (
    <header class="entity-head">
      <nav aria-label="Breadcrumb" class="crumbs">
        {/* No catalog page of its own (T-045): the kind is the way back. */}
        <span>Catalog</span> › <a href={`#/catalog/${s().kind}`}>{kindLabel(s().kind)}</a>
      </nav>
      <div class="entity-title">
        <h1>{displayName(props.entity)}</h1>
        <span class="chip accent">{kindChip()}</span>
        <Show when={s().lifecycle}>
          {(l) => (
            <span class="chip" classList={{ ok: l() === "production" }}>
              {l()}
            </span>
          )}
        </Show>
        <Show when={props.sections?.mine === true}>
          <span class="chip">your team</span>
        </Show>
        <Show when={props.sections?.page ? props.sections : undefined}>
          {(v) => (
            <span class="entity-actions">
              <button
                ref={props.buttonRef}
                type="button"
                class="sections-btn"
                aria-expanded={props.open}
                title={scopeTooltip(v(), displayName(props.entity))}
                onClick={() => props.onToggle()}
              >
                Customize <span class="count">{onCount(v())} on</span>
              </button>
            </span>
          )}
        </Show>
      </div>
      <p class="entity-meta" data-testid="entity-meta">
        <Show when={s().owner}>
          {(o) => (
            <span>
              Owner <RefLink entity={props.entity} target={o()} />
            </span>
          )}
        </Show>
        <Show when={s().system}>
          {(sys) => (
            <span>
              System <RefLink entity={props.entity} target={sys()} />
            </span>
          )}
        </Show>
        <For each={props.entity.links}>
          {(link, i) => (
            <button type="button" class="link entity-link" title={link.url} onClick={() => open(i())}>
              {link.title ?? link.url}
            </button>
          )}
        </For>
      </p>
      <Show when={linkFailed()}>
        <p class="error-text" role="alert">
          Could not open the link.
        </p>
      </Show>
    </header>
  );
}

function EntityBody(props: { entity: EntityDetail; version?: number; baselineTag?: string }) {
  const s = () => props.entity.summary;
  return (
    <div class="entity-grid">
      <Card id="about-title" title="About" class="span-7" tag={props.baselineTag}>
        <Fields
          rows={[
            ["Description", s().description],
            ["Owner", s().owner && <RefLink entity={props.entity} target={s().owner!} />],
            ["System", s().system && <RefLink entity={props.entity} target={s().system!} />],
            ["Domain", text(doc(props.entity).spec?.domain)],
            ["Lifecycle", s().lifecycle],
            ["Type", s().type],
            ["Tags", s().tags.length > 0 && <Chips values={s().tags} />],
          ]}
        />
      </Card>
      <Card id="relations-title" title="Ownership & relations" class="span-5" tag={props.baselineTag}>
        <Show when={s().owner}>{(o) => <OwnerCard entity={props.entity} owner={o()} version={props.version} />}</Show>
        <RelationLists entity={props.entity} />
      </Card>
    </div>
  );
}

function GroupBody(props: { entity: EntityDetail }) {
  const e = () => props.entity;
  const inline = (rels: EntityRelation[]) =>
    rels.length > 0 && (
      <span class="inline-list">
        <For each={rels}>{(r) => <Target rel={r} />}</For>
      </span>
    );
  const owned = () => {
    const rels = of(e(), "ownerOf");
    const order = [...CATALOG_KINDS.map((k) => k.kind), ...rels.map((r) => r.target_kind)];
    const kinds = [...new Set(order)].filter((k) => rels.some((r) => r.target_kind === k));
    return kinds.map((k) => ({ kind: k, rels: rels.filter((r) => r.target_kind === k) }));
  };
  return (
    <div class="entity-grid">
      <Card id="about-title" title="About" class="span-7">
        <Fields
          rows={[
            ["Display name", text(doc(e()).spec?.profile?.displayName)],
            ["Description", e().summary.description],
            ["Email", text(doc(e()).spec?.profile?.email)],
            ["Parent", inline(of(e(), "childOf"))],
            ["Children", inline(of(e(), "parentOf"))],
            ["Slack", e().annotations["slack.com/channel"] && <code>{e().annotations["slack.com/channel"]}</code>],
            ["On-call", e().annotations["pharos.io/oncall"] && <code>{e().annotations["pharos.io/oncall"]}</code>],
          ]}
        />
      </Card>
      <Card id="members-title" title="Members" class="span-5">
        <Show when={of(e(), "hasMember").length > 0} fallback={<p class="muted">No members.</p>}>
          <ul class="plain">
            <For each={of(e(), "hasMember")}>
              {(r) => (
                <li>
                  <Target rel={r} />
                </li>
              )}
            </For>
          </ul>
        </Show>
      </Card>
      <Card id="owns-title" title="Owns" class="span-12">
        <Show when={owned().length > 0} fallback={<p class="muted">Owns nothing in the catalog.</p>}>
          <div class="owns">
            <For each={owned()}>
              {(g) => (
                <div>
                  <h3>{kindLabel(g.kind)}</h3>
                  <ul class="plain">
                    <For each={g.rels}>
                      {(r) => (
                        <li>
                          <Target rel={r} />
                        </li>
                      )}
                    </For>
                  </ul>
                </div>
              )}
            </For>
          </div>
        </Show>
      </Card>
    </div>
  );
}

/**
 * One catalog entity (re-read when `version` changes): header, About, and Ownership & relations; a group shows Members and Owns
 * instead. The platform team's sections for it follow the baseline. Reads only `get_entity`; links open from Rust by (ref, index).
 */
export function EntityPage(props: { entityRef: string; version?: number; recovery?: Recovery }) {
  // `version` changes after each applied sync, so an open page never shows a stale snapshot.
  const [entity] = createResource(
    () => ({ ref: props.entityRef, version: props.version }),
    ({ ref }) => unwrap(commands.getEntity(ref)),
  );
  const notFound = () => {
    const e = entity.error;
    return e instanceof IpcError && (e.kind === "unknownEntity" || e.kind === "badRef");
  };
  const kind = () => refKind(props.entityRef) || "component";
  // One load of the page's sections, shared by the header, the drawer and the cards.
  const sections = createEntitySections(
    () => props.entityRef,
    () => props.version,
  );
  const view = () => sections.loaded()?.view;
  const [open, setOpen] = createSignal(false);
  let customizeButton: HTMLButtonElement | undefined;
  // Closing reloads, so New badges clear and the page shows what the switches saved.
  const close = () => {
    setOpen(false);
    sections.refetch();
    customizeButton?.focus();
  };
  // An entity without a page closes the drawer, so it doesn't reopen by itself on a later entity.
  createEffect(() => {
    if (sections.loaded()?.view.page === null) setOpen(false);
  });
  /** The loaded sections while the drawer is open and the entity has a page. */
  const drawer = () => {
    const l = sections.loaded();
    return open() && l?.view.page ? l : undefined;
  };
  return (
    <section
      class="stack entity-page"
      classList={{ "with-drawer": !!drawer() }}
      data-testid="entity-page"
      data-ref={props.entityRef}
    >
      <Switch>
        <Match when={notFound()}>
          <header class="page-head">
            <h1>Not in the catalog</h1>
          </header>
          <div class="notice">
            <p>
              <code>{props.entityRef}</code> is not in the catalog of the last applied sync.
            </p>
            <a href={`#/catalog/${kind()}`}>Back to {kindLabel(kind())}</a>
          </div>
        </Match>
        <Match when={entity.error}>
          <LoadError title="Could not read this entity." error={entity.error} recovery={props.recovery} />
        </Match>
        <Match when={entity()}>
          {(e) => (
            <>
              <Header
                entity={e()}
                sections={view()}
                open={!!drawer()}
                onToggle={() => (open() ? close() : setOpen(true))}
                buttonRef={(el) => (customizeButton = el)}
              />
              <Show
                when={e().summary.kind === "group"}
                fallback={
                  <EntityBody entity={e()} version={props.version} baselineTag={view()?.page ? "Always shown" : undefined} />
                }
              >
                <GroupBody entity={e()} />
              </Show>
              <EntitySections
                data={sections}
                version={props.version}
                onCustomize={() => setOpen(true)}
                recovery={props.recovery}
              />
              <Show when={drawer()}>
                {(l) => (
                  <CustomizePanel
                    entityRef={l().ref}
                    name={displayName(e())}
                    view={l().view}
                    onChanged={sections.refetch}
                    onClose={close}
                  />
                )}
              </Show>
            </>
          )}
        </Match>
      </Switch>
    </section>
  );
}
