import { createResource, Index, Show } from "solid-js";
import { commands } from "../bindings";
import { unwrap } from "../ipc";
import { InputField, SecretRow } from "./InputField";

/** Shown once after the first apply: the platform's inputs and secrets, before the dashboards. */
export function AboutYou(props: { onContinue: () => void }) {
  const [settings, { refetch }] = createResource(() => unwrap(commands.getSettings()));
  const changed = async () => {
    await refetch();
  };
  // Required inputs first; the sort is stable, so the platform's order holds within each group.
  const inputs = () => [...(settings.latest?.inputs ?? [])].sort((a, b) => Number(b.required) - Number(a.required));

  return (
    <section class="stack" aria-labelledby="about-you">
      <header class="page-head">
        <h1 id="about-you">About you</h1>
      </header>
      <p class="muted">
        The platform asks for a few details so its widgets can show your data. You can change them later in Settings.
      </p>
      <Show when={settings.latest}>
        {(s) => (
          <>
            <Show when={inputs().length > 0}>
              <div class="stack">
                <Index each={inputs()}>{(input) => <InputField input={input()} onChanged={changed} />}</Index>
              </div>
            </Show>
            <Show when={s().secrets.length > 0}>
              <section class="stack" aria-labelledby="about-you-secrets">
                <h2 id="about-you-secrets">Secrets</h2>
                <Index each={s().secrets}>{(secret) => <SecretRow secret={secret()} onChanged={changed} />}</Index>
              </section>
            </Show>
          </>
        )}
      </Show>
      <div class="row">
        <button type="button" class="primary" onClick={props.onContinue}>
          Continue
        </button>
      </div>
    </section>
  );
}
