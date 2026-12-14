import { Show } from "solid-js";

/** What a screen that could not load offers as the next step; Sync now is absent while it is not available. */
export type Recovery = { onSync?: () => void; syncing?: boolean; onSettings: () => void };

/**
 * One pattern for a read that failed (T-044): a plain sentence, the next step (Sync now, Settings),
 * and the raw error folded into Details, never up front.
 */
export function LoadError(props: { title: string; error: unknown; recovery?: Recovery }) {
  const message = () => {
    const e = props.error as { message?: string } | undefined;
    return String(e?.message ?? e);
  };
  return (
    <div class="notice danger load-error" role="alert">
      <strong>{props.title}</strong>
      <p>Sync now to read the platform repo again. If it keeps failing, check the repo in Settings.</p>
      <Show when={props.recovery}>
        {(r) => (
          <div class="load-error-actions">
            <Show when={r().onSync}>
              {(sync) => (
                <button type="button" class="primary" disabled={r().syncing} onClick={() => sync()()}>
                  {r().syncing ? "Syncing…" : "Sync now"}
                </button>
              )}
            </Show>
            <button type="button" onClick={() => r().onSettings()}>
              Open Settings
            </button>
          </div>
        )}
      </Show>
      <details>
        <summary>Details</summary>
        <pre>{message()}</pre>
      </details>
    </div>
  );
}
