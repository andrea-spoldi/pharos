import { createMemo, createSignal, For, onCleanup, onMount, Show } from "solid-js";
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

/** Section ids by their `group`, in template order; ungrouped ones go under "Sections". */
function grouped(sections: EntitySectionView[]): { name: string; ids: string[] }[] {
  const out: { name: string; ids: string[] }[] = [];
  for (const s of sections) {
    const name = s.group ?? "Sections";
    const g = out.find((x) => x.name === name);
    if (g) g.ids.push(s.id);
    else out.push({ name, ids: [s.id] });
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
  // A switch saved under Only made an exception the current view may not show yet (reload pending).
  let madeException = false;
  let heading: HTMLHeadingElement | undefined;
  // New as of opening: opening marks them seen, and a reload after a switch must not clear them.
  const fresh = new Set(props.view.sections.filter((s) => s.new).map((s) => s.id));
  // Rows and radios are keyed by id (strings), so a reload updates them in place and keeps focus.
  const byId = () => new Map(props.view.sections.map((s) => [s.id, s]));
  const groups = createMemo(() => grouped(props.view.sections), undefined, {
    equals: (a, b) => JSON.stringify(a) === JSON.stringify(b),
  });
  const groupNames = () => groups().map((g) => g.name);
  const idsIn = (name: string) => groups().find((g) => g.name === name)?.ids ?? [];
  const saving = () => pending().size > 0;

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

  const scopeIds = (): ChoiceTarget[] => {
    const mine = props.view.mine;
    return [...(mine === true ? ["mine" as const] : mine === false ? ["others" as const] : []), "all", "entity"];
  };
  const scopeText = (id: ChoiceTarget): { title: string; sub: string } => {
    switch (id) {
      case "mine":
        return { title: "Components my team owns", sub: `Owned by ${props.view.team ?? "your team"}` };
      case "others":
        return { title: "Other teams' components", sub: "Owned by other teams" };
      case "all":
        return { title: "All components", sub: "Every component this page applies to" };
      case "entity":
        return { title: `Only ${props.name}`, sub: "An exception for this component" };
    }
  };

  const choose = async (next: ChoiceTarget) => {
    const leaving = scope() === "entity" && next !== "entity";
    setScope(next);
    const exists = madeException || (props.view.has_override && cleared !== props.view);
    if (!leaving || !exists) return;
    cleared = props.view;
    madeException = false;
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
    const hadFocus = document.activeElement === el;
    setPending(new Set([...pending(), s.id]));
    setError(undefined);
    const target = scope();
    try {
      await unwrap(commands.setSectionChoice(props.entityRef, target, s.id, on));
      if (target === "entity") madeException = true;
    } catch (e) {
      el.checked = !on;
      setError(toIpcError(e).message);
    } finally {
      const rest = new Set(pending());
      rest.delete(s.id);
      setPending(rest);
      // A disabled control can lose focus; hand it back once the switch is usable again.
      if (hadFocus && (document.activeElement === document.body || document.activeElement === null)) el.focus();
      props.onChanged();
    }
  };

  const counts = () => {
    const available = props.view.sections.filter(isAvailable);
    const on = available.filter((s) => s.enabled);
    return {
      on: on.length,
      calls: on.filter((s) => !awaiting(s) && (s.needs.hosts?.length || s.needs.executables?.length)).length,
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
            <For each={scopeIds()}>
              {(id) => (
                <label class="scope-opt" classList={{ selected: scope() === id }}>
                  <input
                    type="radio"
                    name="customize-scope"
                    value={id}
                    checked={scope() === id}
                    disabled={saving()}
                    onChange={() => void choose(id)}
                  />
                  <span>
                    {scopeText(id).title}
                    <small>{scopeText(id).sub}</small>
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
        <For each={groupNames()}>
          {(name) => (
            <div class="sec-group">
              <h3>{name}</h3>
              <For each={idsIn(name)}>
                {(id) => {
                  const s = () => byId().get(id)!;
                  const ok = () => isAvailable(s());
                  const needs = () => needsLine(s().needs);
                  return (
                    <Show when={byId().get(id)}>
                      <div class="sec" classList={{ unavailable: !ok() }}>
                        <div class="txt">
                          <p class="t">
                            {s().title}
                            <Show when={fresh.has(id)}>
                              <span class="badge-new">New</span>
                            </Show>
                            <Show when={ok() && awaiting(s())}>
                              <span class="badge-wait">Needs approval</span>
                            </Show>
                          </p>
                          <Show when={s().description}>{(d) => <p class="d">{d()}</p>}</Show>
                          <Show when={ok() && needs()}>
                            <p class="needs">{needs()}</p>
                          </Show>
                          <For each={ok() ? [] : s().missing_annotations}>
                            {(key) => (
                              <p class="needs">
                                Not available: add the <code>{key}</code> annotation to this component
                              </p>
                            )}
                          </For>
                          <For each={ok() ? [] : s().missing_fields}>
                            {(field) => <p class="needs">Not available: this component has no {field}</p>}
                          </For>
                        </div>
                        <label class="switch">
                          <input
                            type="checkbox"
                            aria-label={`Show ${s().title}`}
                            checked={ok() && s().enabled}
                            disabled={!ok() || pending().has(id)}
                            onChange={(e) => void toggle(s(), e.currentTarget)}
                          />
                          <span />
                        </label>
                      </div>
                    </Show>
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
