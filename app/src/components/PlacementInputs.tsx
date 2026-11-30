import { createSignal, For, Show } from "solid-js";
import { commands, type InputDef } from "../bindings";
import { toIpcError, unwrap } from "../ipc";

/**
 * The fields for one placement's inputs. Values are batched and saved in one call; only the
 * fields that changed are sent (cleared sends null). A copied template shows read-only until
 * the user chooses to replace it.
 */
export function PlacementInputs(props: {
  dashboardId: string;
  placementId: number;
  defs: Record<string, InputDef>;
  /** Values the user typed for this placement. */
  typed: Record<string, string>;
  /** Manifest-style values Customize copied; may hold templates. */
  copied: Record<string, string>;
  /** Keys with no value yet. */
  missing: string[];
  onSaved: () => void;
}) {
  const [edits, setEdits] = createSignal<Record<string, string>>({});
  const [replacing, setReplacing] = createSignal<Record<string, boolean>>({});
  const [error, setError] = createSignal<string>();
  const [busy, setBusy] = createSignal(false);
  const idBase = `placement-${props.placementId}-input`;

  const isMissing = (key: string) => props.missing.includes(key);
  /** Missing and required first, then the rest; alphabetical within each group. */
  const keys = () => {
    const rank = (k: string) => (isMissing(k) ? 0 : props.defs[k]?.required === true ? 1 : 2);
    return Object.keys(props.defs).sort((a, b) => rank(a) - rank(b) || a.localeCompare(b));
  };
  const isCopied = (key: string) => props.typed[key] === undefined && props.copied[key] !== undefined && !replacing()[key];
  const current = (key: string) => edits()[key] ?? props.typed[key] ?? "";
  const changes = () => {
    const out: Record<string, string | null> = {};
    for (const [key, raw] of Object.entries(edits())) {
      const value = raw.trim();
      if (value === (props.typed[key] ?? "")) continue;
      out[key] = value || null;
    }
    return out;
  };

  const save = async () => {
    const values = changes();
    if (Object.keys(values).length === 0) return;
    setBusy(true);
    setError(undefined);
    try {
      await unwrap(commands.setPlacementInputs(props.dashboardId, props.placementId, values));
      setEdits({});
      setReplacing({});
      props.onSaved();
    } catch (e) {
      setError(toIpcError(e).message);
    } finally {
      setBusy(false);
    }
  };

  return (
    <form
      class="stack"
      onSubmit={(e) => {
        e.preventDefault();
        void save();
      }}
    >
      <For each={keys()}>
        {(key) => {
          const def = () => props.defs[key];
          const required = () => def().required === true || isMissing(key);
          const control = `${idBase}-${key}`;
          const set = (v: string) => setEdits({ ...edits(), [key]: v });
          return (
            <div class="field">
              <div class="row field-head">
                <label for={control}>
                  <span>
                    {def().label ?? key}
                    <Show when={required()}>
                      <span aria-hidden="true"> *</span>
                    </Show>
                  </span>
                </label>
              </div>
              <Show
                when={!isCopied(key)}
                fallback={
                  <div class="row">
                    <code id={control}>{props.copied[key]}</code>
                    <button type="button" aria-label={`Replace ${def().label ?? key}`} onClick={() => setReplacing({ ...replacing(), [key]: true })}>
                      Replace
                    </button>
                  </div>
                }
              >
                <Show
                  when={def().type === "enum" && (def().values?.length ?? 0) > 0}
                  fallback={
                    <input
                      id={control}
                      aria-required={required() || undefined}
                      placeholder={def().default ?? undefined}
                      value={current(key)}
                      onInput={(e) => set(e.currentTarget.value)}
                    />
                  }
                >
                  <select id={control} aria-required={required() || undefined} value={current(key)} onChange={(e) => set(e.currentTarget.value)}>
                    <option value="" />
                    <For each={def().values}>{(c) => <option value={c}>{c}</option>}</For>
                  </select>
                </Show>
              </Show>
            </div>
          );
        }}
      </For>
      <Show when={error()}>
        {(msg) => (
          <p class="danger-text" role="alert">
            {msg()}
          </p>
        )}
      </Show>
      <div class="row">
        <button type="submit" disabled={busy() || Object.keys(changes()).length === 0}>
          Save
        </button>
      </div>
    </form>
  );
}
