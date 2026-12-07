import { createSignal, For, onCleanup, onMount, Show } from "solid-js";
import { commands, type Capabilities, type ChoiceTarget, type EntitySections, type EntitySectionView } from "../bindings";
import { isAvailable } from "../entitySections";
import { toIpcError, unwrap } from "../ipc";

/** What a section needs, for its needs line: hosts (no scheme), then programs, then files. */
export function needsLine(c: Capabilities): string {
  return [
    ...(c.hosts ?? []).map((h) => `calls ${h.replace(/^[a-z][a-z0-9+.-]*:\/\//i, "")}`),
    ...(c.executables ?? []).map((e) => `runs ${e}`),
    ...(c.paths ?? []).map((p) => `reads ${p}`),
  ].join(" · ");
}

/** The scope the page shows now: the exception, else the user's team scope, else all. */
const initialScope = (v: EntitySections): ChoiceTarget =>
  v.has_override ? "entity" : v.mine === true ? "mine" : v.mine === false ? "others" : "all";

const awaiting = (s: EntitySectionView) => s.placement.status.kind === "needsApproval";

/** Sections by their `group`, in template order; ungrouped ones go under "Sections". */
function grouped(sections: EntitySectionView[]): { name: string; sections: EntitySectionView[] }[] {
  const out: { name: string; sections: EntitySectionView[] }[] = [];
  for (const s of sections) {
    const name = s.group ?? "Sections";
    const g = out.find((x) => x.name === name);
    if (g) g.sections.push(s);
    else out.push({ name, sections: [s] });
  }
  return out;
}

/**
 * "Customize this page" (T-037b): where switches write (Apply to), and one switch per optional
 * section. Each switch saves that one section into the chosen scope (D-056); the state shown is
 * always the engine's resolved `enabled`. Mounted per entity, so a switch never writes to another.
 */
export function CustomizePanel(props: {
  entityRef: string;
  name: string;
  view: EntitySections;
  onChanged: () => void;
  onClose: () => void;
}) {
  // Read once: the drawer is remounted for another entity, so this never carries over.
  const [scope, setScope] = createSignal<ChoiceTarget>(initialScope(props.view));
  const [pending, setPending] = createSignal<ReadonlySet<string>>(new Set());
  const [error, setError] = createSignal<string>();
  // The exception this drawer already deleted; another delete waits for a reload that still has one.
  let cleared: EntitySections | undefined;
  let heading: HTMLHeadingElement | undefined;

  onMount(() => {
    heading?.focus();
    // New badges stay until the drawer closes; the page reloads then.
    void commands.markSectionsSeen(props.entityRef);
  });
  const onKey = (e: KeyboardEvent) => {
    if (e.key === "Escape") props.onClose();
  };
  document.addEventListener("keydown", onKey);
  onCleanup(() => document.removeEventListener("keydown", onKey));

  const scopes = () => {
    const v = props.view;
    const team =
      v.mine === true
        ? [{ id: "mine" as const, title: "Components my team owns", sub: `Owned by ${v.team ?? "your team"}` }]
        : v.mine === false
          ? [{ id: "others" as const, title: "Other teams' components", sub: "Owned by other teams" }]
          : [];
    return [
      ...team,
      { id: "all" as const, title: "All components", sub: "Every component this page applies to" },
      { id: "entity" as const, title: `Only ${props.name}`, sub: "An exception for this component" },
    ];
  };

  const choose = async (next: ChoiceTarget) => {
    const leaving = scope() === "entity" && next !== "entity";
    setScope(next);
    if (!leaving || !props.view.has_override || cleared === props.view) return;
    cleared = props.view;
    setError(undefined);
    try {
      await unwrap(commands.saveSectionChoices(props.entityRef, "entity", {}));
    } catch (e) {
      cleared = undefined;
      setError(toIpcError(e).message);
    } finally {
      props.onChanged();
    }
  };

  const toggle = async (s: EntitySectionView, el: HTMLInputElement) => {
    const on = el.checked;
    if (pending().has(s.id)) return;
    setPending(new Set([...pending(), s.id]));
    setError(undefined);
    try {
      await unwrap(commands.setSectionChoice(props.entityRef, scope(), s.id, on));
    } catch (e) {
      el.checked = !on;
      setError(toIpcError(e).message);
    } finally {
      const rest = new Set(pending());
      rest.delete(s.id);
      setPending(rest);
      props.onChanged();
    }
  };

  const counts = () => {
    const available = props.view.sections.filter(isAvailable);
    const on = available.filter((s) => s.enabled);
    return {
      on: on.length,
      calls: on.filter((s) => !awaiting(s) && needsLine(s.needs) !== "").length,
      waiting: on.filter(awaiting).length,
      off: available.length - on.length,
    };
  };

  return (
    <aside class="drawer" aria-labelledby="customize-title">
      <div class="drawer-head">
        <h2 id="customize-title" tabindex="-1" ref={heading}>
          Customize this page
        </h2>
        <button type="button" class="drawer-close" aria-label="Close" onClick={() => props.onClose()}>
          ✕
        </button>
      </div>
      <div class="drawer-body">
        <Show when={error()}>
          {(msg) => (
            <div class="notice danger" role="alert">
              <strong>Could not save your choice</strong>
              <p>{msg()}</p>
            </div>
          )}
        </Show>
        <fieldset class="scope-group">
          <legend class="field-label">Apply to</legend>
          <div class="scope-list">
            <For each={scopes()}>
              {(o) => (
                <label class="scope-opt" classList={{ selected: scope() === o.id }}>
                  <input type="radio" name="customize-scope" value={o.id} checked={scope() === o.id} onChange={() => void choose(o.id)} />
                  <span>
                    {o.title}
                    <small>{o.sub}</small>
                  </span>
                </label>
              )}
            </For>
          </div>
        </fieldset>
        <div class="sec-group">
          <h3>Always shown</h3>
          <div class="sec">
            <div class="txt">
              <p class="t">About</p>
              <p class="d">Description, owner, system, lifecycle, tags.</p>
            </div>
            <span class="lock">Always shown</span>
          </div>
          <div class="sec">
            <div class="txt">
              <p class="t">Ownership &amp; relations</p>
              <p class="d">Owning team, dependencies, APIs, consumers.</p>
            </div>
            <span class="lock">Always shown</span>
          </div>
        </div>
        <For each={grouped(props.view.sections)}>
          {(g) => (
            <div class="sec-group">
              <h3>{g.name}</h3>
              <For each={g.sections}>
                {(s) => {
                  const ok = isAvailable(s);
                  const needs = needsLine(s.needs);
                  return (
                    <div class="sec" classList={{ unavailable: !ok }}>
                      <div class="txt">
                        <p class="t">
                          {s.title}
                          <Show when={s.new}>
                            <span class="badge-new">New</span>
                          </Show>
                          <Show when={ok && awaiting(s)}>
                            <span class="badge-wait">Needs approval</span>
                          </Show>
                        </p>
                        <Show when={s.description}>{(d) => <p class="d">{d()}</p>}</Show>
                        <Show when={ok && needs}>
                          <p class="needs">{needs}</p>
                        </Show>
                        <For each={ok ? [] : s.missing_annotations}>
                          {(key) => (
                            <p class="needs">
                              Not available: add the <code>{key}</code> annotation to this component
                            </p>
                          )}
                        </For>
                        <For each={ok ? [] : s.missing_fields}>
                          {(field) => <p class="needs">Not available: this component has no {field}</p>}
                        </For>
                      </div>
                      <label class="switch">
                        <input
                          type="checkbox"
                          aria-label={`Show ${s.title}`}
                          checked={ok && s.enabled}
                          disabled={!ok || pending().has(s.id)}
                          onChange={(e) => void toggle(s, e.currentTarget)}
                        />
                        <span />
                      </label>
                    </div>
                  );
                }}
              </For>
            </div>
          )}
        </For>
      </div>
      <div class="drawer-foot">
        <span>
          <b>{counts().on}</b> optional sections on · <b>{counts().calls}</b> make calls or run commands
          <Show when={counts().waiting > 0}>
            {" "}
            · <b>{counts().waiting}</b> awaiting approval
          </Show>
        </span>
        <span>
          Sections that are off don't run: no calls, no commands, no approval or setup prompts.
          <Show when={counts().off > 0}>
            {` ${counts().off} available section${counts().off === 1 ? " is" : "s are"} off.`}
          </Show>
        </span>
      </div>
    </aside>
  );
}
