import { createSignal, For, Match, Show, Switch } from "solid-js";
import { commands, type InputView, type SecretView } from "../bindings";
import { type IpcError, toIpcError, unwrap } from "../ipc";
import { Dialog } from "./Dialog";

/** A platform input, saved as you commit it (blur, or a pick in a select). */
export function InputField(props: { input: InputView; onChanged: () => Promise<void> }) {
  const [saved, setSaved] = createSignal(false);
  const [error, setError] = createSignal<IpcError>();
  const id = () => `setting-input-${props.input.key}`;
  const shown = () => props.input.value ?? props.input.default ?? "";

  const save = async (value: string) => {
    // Leaving a field untouched must not pin the default as the user's own value.
    if (value.trim() === shown()) return;
    setError(undefined);
    setSaved(false);
    try {
      await unwrap(commands.setInput(props.input.key, value.trim() || null));
      setSaved(true);
      setTimeout(() => setSaved(false), 2000);
      await props.onChanged();
    } catch (err) {
      setError(toIpcError(err));
    }
  };

  // The stale warning and save errors describe the control, so screen readers hear them on focus.
  const describedBy = () =>
    [props.input.stale && `${id()}-stale`, error() && `${id()}-error`].filter(Boolean).join(" ") || undefined;
  const invalid = () => props.input.stale || !!error() || undefined;

  return (
    <div class="field" id={id()}>
      <div class="row field-head">
        <label for={`${id()}-control`}>
          <span>
            {props.input.label ?? props.input.key}
            <Show when={props.input.required}>
              <span aria-hidden="true"> *</span>
            </Show>
          </span>
        </label>
        {/* Always mounted so the live region announces "Saved" when its text appears. */}
        <span class="muted" role="status">
          {saved() ? "Saved" : ""}
        </span>
      </div>
      <Switch>
        <Match when={props.input.type === "enum"}>
          <select
            id={`${id()}-control`}
            aria-required={props.input.required || undefined}
            aria-invalid={invalid()}
            aria-describedby={describedBy()}
            value={shown()}
            onChange={(e) => save(e.currentTarget.value)}
          >
            <option value="" />
            <For each={props.input.choices}>{(c) => <option value={c}>{c}</option>}</For>
          </select>
        </Match>
        <Match when={props.input.type === "string"}>
          <input
            id={`${id()}-control`}
            aria-required={props.input.required || undefined}
            aria-invalid={invalid()}
            aria-describedby={describedBy()}
            value={shown()}
            onBlur={(e) => save(e.currentTarget.value)}
          />
        </Match>
      </Switch>
      <Show when={props.input.stale}>
        <p class="warning" id={`${id()}-stale`}>
          {props.input.value} is no longer offered, pick another
        </p>
      </Show>
      <Show when={error()}>
        {(e) => (
          <p class="danger-text" id={`${id()}-error`}>
            {e().message}
          </p>
        )}
      </Show>
    </div>
  );
}

/** A platform secret: the value goes to the OS keyring and is never shown again. */
export function SecretRow(props: { secret: SecretView; onChanged: () => Promise<void> }) {
  const [editing, setEditing] = createSignal(false);
  const [value, setValue] = createSignal("");
  const [confirming, setConfirming] = createSignal(false);
  const [error, setError] = createSignal<IpcError>();
  const id = () => `setting-secret-${props.secret.name}`;

  const attempt = async (step: () => Promise<void>) => {
    setError(undefined);
    try {
      await step();
    } catch (err) {
      setError(toIpcError(err));
    }
  };
  const save = () =>
    attempt(async () => {
      await unwrap(commands.setSecret(props.secret.name, value()));
      setValue("");
      setEditing(false);
      await props.onChanged();
    });
  const remove = () =>
    attempt(async () => {
      setConfirming(false);
      await unwrap(commands.removeSecret(props.secret.name));
      await props.onChanged();
    });

  return (
    <div class="field" id={id()} data-testid={`secret-${props.secret.name}`}>
      <div class="row field-head">
        <code class="secret-name">{props.secret.name}</code>
        <span class={props.secret.set ? "ok" : "muted"}>{props.secret.set ? "Set" : "Not set"}</span>
      </div>
      <Show when={props.secret.description}>{(d) => <p class="muted">{d()}</p>}</Show>
      <Show
        when={!props.secret.set || editing()}
        fallback={
          <div class="row">
            <button type="button" onClick={() => setEditing(true)}>
              Replace
            </button>
            <button type="button" onClick={() => setConfirming(true)}>
              Remove
            </button>
          </div>
        }
      >
        <form
          class="row"
          onSubmit={(e) => {
            e.preventDefault();
            void save();
          }}
        >
          <input
            type="password"
            autocomplete="off"
            aria-label={`${props.secret.name} value`}
            aria-invalid={!!error() || undefined}
            aria-describedby={error() ? `${id()}-error` : undefined}
            value={value()}
            onInput={(e) => setValue(e.currentTarget.value)}
          />
          <button type="submit" disabled={!value().trim()}>
            Save
          </button>
        </form>
      </Show>
      <Show when={error()}>
        {(e) => (
          <p class="danger-text" id={`${id()}-error`}>
            {e().message}
          </p>
        )}
      </Show>
      <Dialog
        title={`Remove ${props.secret.name}?`}
        open={confirming()}
        onClose={() => setConfirming(false)}
        actions={
          <>
            <button type="button" onClick={() => setConfirming(false)}>
              Cancel
            </button>
            <button type="button" class="danger" onClick={remove}>
              Remove
            </button>
          </>
        }
      >
        <p>The value is deleted from your OS keyring. Widgets that need it will ask for setup again.</p>
      </Dialog>
    </div>
  );
}
