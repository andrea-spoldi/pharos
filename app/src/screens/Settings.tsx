import { useSearchParams } from "@solidjs/router";
import { createEffect, createResource, createSignal, For, Index, on, Show } from "solid-js";
import { commands, type PlatformRef, type RepoSource, type StoredRef } from "../bindings";
import { type IpcError, toIpcError, unwrap } from "../ipc";
import { Dialog } from "../components/Dialog";
import { InputField, SecretRow } from "../components/InputField";
import { shortCommit } from "../components/SyncReview";
import { ThemeControl } from "../components/ThemeControl";

function ago(unixSeconds: number): string {
  const s = Math.max(0, Math.floor(Date.now() / 1000) - unixSeconds);
  if (s < 60) return "just now";
  if (s < 3600) return `${Math.floor(s / 60)}m ago`;
  if (s < 86400) return `${Math.floor(s / 3600)}h ago`;
  return `${Math.floor(s / 86400)}d ago`;
}

/**
 * Platform inputs (saved as you edit) and secrets (OS keyring only; values are never shown
 * again), and where command widgets find programs. `?focus=input:KEY|secret:NAME|search-path`
 * focuses a field, e.g. from a Needs setup or Program not found card.
 * `onChanged` reloads the dashboards so statuses follow without a sync.
 */
export function Settings(props: {
  source: RepoSource;
  onChanged: () => void;
  onDisconnected: (prev: { url: string; branch: string }) => void;
}) {
  // Keyed on the applied commit: a sync applied while Settings is open reloads it.
  const [settings, { refetch }] = createResource(
    () => ({ commit: props.source.synced_commit }),
    () => unwrap(commands.getSettings()),
  );
  const [params] = useSearchParams<{ focus?: string }>();
  const changed = async () => {
    props.onChanged();
    await refetch();
  };

  // Once per visit: refetches after each save must not pull focus back to the linked field.
  let focused = false;
  createEffect(
    on(
      () => settings.latest,
      (s) => {
        if (focused || !s || !params.focus) return;
        focused = true;
        const [kind, key] = params.focus.split(":");
        const target = key === undefined ? `#setting-${kind}` : `#setting-${kind}-${CSS.escape(key)}`;
        const field = document.querySelector<HTMLElement>(`${target} :is(input, select, textarea)`);
        field?.scrollIntoView({ block: "center" });
        field?.focus();
      },
      { defer: false },
    ),
  );

  const src = () => props.source;
  const [disconnecting, setDisconnecting] = createSignal(false);

  return (
    <section class="stack settings">
      <header class="page-head">
        <h1>Settings</h1>
      </header>
      <section class="stack" aria-labelledby="settings-appearance">
        <h2 id="settings-appearance">Appearance</h2>
        <ThemeControl />
      </section>

      <Show when={settings.error}>
        <div class="notice danger" role="alert">
          <strong>Could not load settings</strong>
          <pre>{String(settings.error?.message ?? settings.error)}</pre>
        </div>
      </Show>
      <Show when={settings.latest}>
        {(s) => (
          <>
            <section class="stack" aria-labelledby="settings-repo">
              <h2 id="settings-repo">Repository</h2>
              <p>
                <code>{src().url}</code> · <code>{src().branch}</code>
                <Show when={src().synced_commit} fallback={<> · Not synced yet</>}>
                  {(c) => (
                    <>
                      {" "}
                      · <code>{shortCommit(c())}</code>
                      <Show when={src().synced_at}>{(at) => <> · synced {ago(at())}</>}</Show>
                    </>
                  )}
                </Show>
              </p>
              <div class="row">
                <button type="button" onClick={() => setDisconnecting(true)}>
                  Disconnect…
                </button>
              </div>
              <DisconnectDialog
                open={disconnecting()}
                url={src().url}
                platform={s().platform}
                onClose={() => setDisconnecting(false)}
                onDone={() => props.onDisconnected({ url: src().url, branch: src().branch })}
              />
            </section>

            <section class="stack" aria-labelledby="settings-details">
              <h2 id="settings-details">Your details</h2>
              <Show when={s().platform} fallback={<p class="muted">Available after the first sync</p>}>
                {/* Index keeps each field mounted across refetches, so focus survives a save. */}
                <Index each={s().inputs} fallback={<p class="muted">The platform asks for no details.</p>}>
                  {(input) => <InputField input={input()} onChanged={changed} />}
                </Index>
              </Show>
            </section>

            <section class="stack" aria-labelledby="settings-secrets">
              <h2 id="settings-secrets">Secrets</h2>
              <Show when={s().platform} fallback={<p class="muted">Available after the first sync</p>}>
                <Index each={s().secrets} fallback={<p class="muted">The platform declares no secrets.</p>}>
                  {(secret) => <SecretRow secret={secret()} onChanged={changed} />}
                </Index>
              </Show>
            </section>

            <section class="stack" aria-labelledby="settings-programs">
              <h2 id="settings-programs">Programs</h2>
              <SearchPathField />
            </section>

            <Show when={s().unused.length}>
              <section class="stack" aria-labelledby="settings-unused" data-testid="unused">
                <h2 id="settings-unused">No longer used</h2>
                <p class="muted">Stored for a platform or setting the repo no longer declares.</p>
                <ul class="plain">
                  <For each={s().unused}>{(u) => <UnusedRow row={u} onChanged={changed} />}</For>
                </ul>
              </section>
            </Show>
          </>
        )}
      </Show>
    </section>
  );
}

/**
 * Folders where command widgets look up programs like `kubectl`, one per line. Apps opened
 * from Finder don't see the shell's PATH, so this is the user's to set (D-033). Which programs
 * may run still comes from the capability review.
 */
function SearchPathField() {
  const [path, { mutate }] = createResource(() => unwrap(commands.getSearchPath()));
  const [saved, setSaved] = createSignal(false);
  const [error, setError] = createSignal<IpcError>();
  const id = "setting-search-path";

  const save = async (entries: string[]) => {
    setError(undefined);
    setSaved(false);
    try {
      await unwrap(commands.setSearchPath(entries));
      mutate(await unwrap(commands.getSearchPath()));
      setSaved(true);
      setTimeout(() => setSaved(false), 2000);
    } catch (err) {
      setError(toIpcError(err));
    }
  };
  const onBlur = (text: string) => {
    const entries = text.split("\n").map((l) => l.trim()).filter(Boolean);
    if (entries.join("\n") === (path.latest ?? []).join("\n")) return;
    void save(entries);
  };

  return (
    <div class="field" id={id}>
      <div class="row field-head">
        <label for={`${id}-control`}>Program search path</label>
        <span class="muted" role="status">
          {saved() ? "Saved" : ""}
        </span>
      </div>
      <p class="muted" id={`${id}-help`}>
        One folder per line, searched in order. Start a line with <code>~/</code> for your home folder.
      </p>
      <textarea
        id={`${id}-control`}
        rows={Math.max(3, (path.latest?.length ?? 0) + 1)}
        spellcheck={false}
        aria-describedby={[`${id}-help`, error() && `${id}-error`].filter(Boolean).join(" ")}
        aria-invalid={!!error() || undefined}
        value={(path.latest ?? []).join("\n")}
        onBlur={(e) => onBlur(e.currentTarget.value)}
      />
      <Show when={error()}>
        {(e) => (
          <p class="danger-text" id={`${id}-error`}>
            {e().message}
          </p>
        )}
      </Show>
      <div class="row">
        <button type="button" onClick={() => save([])}>
          Restore defaults
        </button>
      </div>
    </div>
  );
}

/** Forgets the repo; the checkbox (off by default) also forgets this platform's details. */
function DisconnectDialog(props: {
  open: boolean;
  url: string;
  platform: PlatformRef | null;
  onClose: () => void;
  onDone: () => void;
}) {
  const [forget, setForget] = createSignal(false);
  const [busy, setBusy] = createSignal(false);
  const [error, setError] = createSignal<IpcError>();
  const close = () => {
    setForget(false);
    setError(undefined);
    props.onClose();
  };
  const disconnect = async () => {
    setBusy(true);
    setError(undefined);
    try {
      await unwrap(commands.disconnect(forget()));
      props.onDone();
    } catch (err) {
      setError(toIpcError(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Dialog
      title="Disconnect"
      open={props.open}
      onClose={close}
      actions={
        <>
          <button type="button" onClick={close}>
            Cancel
          </button>
          <button type="button" class="danger" onClick={disconnect} disabled={busy()}>
            Disconnect
          </button>
        </>
      }
    >
      <p>
        Disconnect from <code>{props.url}</code>? The app forgets the repo, its dashboards and your approval. You'll connect again
        from the start.
      </p>
      <Show when={props.platform}>
        {(p) => (
          <label class="row">
            <input type="checkbox" checked={forget()} onChange={(e) => setForget(e.currentTarget.checked)} />
            Also forget my details and secrets for {p().title ?? p().name}
          </label>
        )}
      </Show>
      <Show when={error()}>{(e) => <p class="danger-text">{e().message}</p>}</Show>
    </Dialog>
  );
}

function UnusedRow(props: { row: StoredRef; onChanged: () => Promise<void> }) {
  const [confirming, setConfirming] = createSignal(false);
  const [error, setError] = createSignal<IpcError>();
  const remove = async () => {
    setConfirming(false);
    setError(undefined);
    try {
      await unwrap(commands.removeStored(props.row.platform, props.row.kind, props.row.key));
      await props.onChanged();
    } catch (err) {
      setError(toIpcError(err));
    }
  };
  return (
    <li class="stack">
      <div class="row spread">
        <span>
          <code>{props.row.key}</code> · {props.row.platform}
        </span>
        <button type="button" onClick={() => setConfirming(true)}>
          Remove
        </button>
      </div>
      <Show when={error()}>{(e) => <p class="danger-text">{e().message}</p>}</Show>
      <Dialog
        title={`Remove ${props.row.key}?`}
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
        <p>
          {props.row.kind === "secret"
            ? "The value is deleted from your OS keyring."
            : "Your saved value is deleted."}{" "}
          {props.row.platform} no longer declares it, so nothing uses it.
        </p>
      </Dialog>
    </li>
  );
}
