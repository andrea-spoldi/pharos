import { createResource, createSignal, Match, Show, Switch } from "solid-js";
import { type BundledPlatformInfo, commands, type ErrorKind, type RepoSource } from "../bindings";
import { type IpcError, toIpcError, unwrap } from "../ipc";

const ERROR_TITLES: Partial<Record<ErrorKind, string>> = {
  invalidBranch: "That branch name isn't valid",
  git: "git could not clone the repository",
  gitTimedOut: "git took too long and was stopped",
  sourceExists: "A platform repo is already connected",
};

const GIT_HINT =
  "The message above is git's own. Check the URL and branch, and that you can clone it from a terminal. " +
  "For an SSH URL, connect to the host once from a terminal so its host key is known.";

/** `initialUrl` / `initialBranch` pre-fill the form, e.g. after disconnecting to fix the URL. */
export function Onboarding(props: {
  onConnected: (source: RepoSource) => void;
  initialUrl?: string;
  initialBranch?: string;
}) {
  const [git, { refetch }] = createResource(() => unwrap(commands.gitVersion()));
  // Reading an errored resource throws, so gate on its state instead.
  const gitFound = () => git.state === "ready";
  const [url, setUrl] = createSignal(props.initialUrl ?? "");
  const [branch, setBranch] = createSignal(props.initialBranch ?? "main");
  const [busy, setBusy] = createSignal(false);
  const [error, setError] = createSignal<IpcError>();
  // A branded build's repo (T-013). Any failure means "no built-in repo": today's form.
  const [bundled] = createResource(async (): Promise<BundledPlatformInfo | null> => {
    try {
      return await unwrap(commands.bundledPlatform());
    } catch {
      return null;
    }
  });
  // The user's explicit pick; until then, leaving another repo opens the form pre-filled with it.
  const [choice, setChoice] = createSignal<"bundled" | "other">();
  const oneClick = () => {
    const b = bundled();
    if (!b || choice() === "other") return undefined;
    return choice() === "bundled" || !props.initialUrl || props.initialUrl === b.url ? b : undefined;
  };

  const connect = async (clone: () => Promise<RepoSource>) => {
    if (busy()) return;
    setBusy(true);
    setError(undefined);
    try {
      props.onConnected(await clone());
    } catch (err) {
      setError(toIpcError(err));
    } finally {
      setBusy(false);
    }
  };
  const submit = (e: SubmitEvent) => {
    e.preventDefault();
    void connect(() => unwrap(commands.addSource(url(), branch())));
  };
  const useBundled = () => {
    setChoice("bundled");
    setError(undefined);
  };
  const useDifferent = () => {
    setChoice("other");
    setError(undefined);
    if (props.initialUrl === bundled()?.url) setUrl("");
  };

  return (
    <main class="screen onboarding">
      <Show when={!bundled.loading}>
        <header>
          <Show
            when={oneClick()}
            fallback={
              <>
                <h1>Connect your platform repo</h1>
                <p class="muted">
                  Pharos shows the widgets and dashboards your platform team keeps in a git repo. It
                  clones the repo into its own data folder and never writes back to it.
                </p>
              </>
            }
          >
            {(b) => <h1>{b().name}</h1>}
          </Show>
        </header>
      </Show>

      <section class="git-check" aria-live="polite">
        <Switch>
          <Match when={git.loading}>
            <p class="muted">Checking for git…</p>
          </Match>
          <Match when={git.error}>
            <div class="notice danger" role="alert">
              <strong>git was not found</strong>
              <p>
                Pharos uses the git on your PATH, with your SSH keys and credential helpers.
                Install git (on macOS: <code>xcode-select --install</code>), then check again.
              </p>
              <button type="button" onClick={refetch}>
                Check again
              </button>
            </div>
          </Match>
          <Match when={gitFound()}>
            <p class="ok" data-testid="git-version">
              ✓ {git()}
            </p>
          </Match>
        </Switch>
      </section>

      <Show when={gitFound() && !bundled.loading && oneClick()}>
        {(b) => (
          <section class="stack bundled-repo">
            <p>Your platform team set this app up to use:</p>
            <p class="bundled-repo-ref">
              <code>{b().url}</code> ({b().branch})
            </p>
            <div class="row">
              <button type="button" class="primary" disabled={busy()} onClick={() => void connect(() => unwrap(commands.connectBundled()))}>
                {busy() ? "Cloning…" : "Connect"}
              </button>
              <Show when={busy()}>
                <span class="muted" role="status">
                  Cloning the repo. This can take a minute.
                </span>
              </Show>
            </div>
            <button type="button" class="link" disabled={busy()} onClick={useDifferent}>
              Use a different repo…
            </button>
          </section>
        )}
      </Show>

      <Show when={gitFound() && !bundled.loading && !oneClick()}>
        <form class="stack" onSubmit={submit}>
          <label>
            <span>Repository URL or local path</span>
            <input
              name="url"
              value={url()}
              onInput={(e) => setUrl(e.currentTarget.value)}
              placeholder="git@gitlab.acme:platform/pharos.git or ~/src/platform-repo"
              autofocus
              autocomplete="off"
              autocapitalize="off"
              spellcheck={false}
              disabled={busy()}
            />
          </label>
          <label>
            <span>Branch</span>
            <input
              name="branch"
              value={branch()}
              onInput={(e) => setBranch(e.currentTarget.value)}
              autocomplete="off"
              autocapitalize="off"
              spellcheck={false}
              disabled={busy()}
            />
          </label>
          <div class="row">
            <button type="submit" class="primary" disabled={busy() || !url().trim() || !branch().trim()}>
              {busy() ? "Cloning…" : "Connect"}
            </button>
            <Show when={busy()}>
              <span class="muted" role="status">
                Cloning the repo. This can take a minute.
              </span>
            </Show>
          </div>
          <Show when={bundled()}>
            <button type="button" class="link" disabled={busy()} onClick={useBundled}>
              Use the built-in repo
            </button>
          </Show>
        </form>
      </Show>

      <Show when={error()}>
        {(err) => (
          <div class="notice danger" role="alert">
            <strong>{ERROR_TITLES[err().kind] ?? "Something went wrong"}</strong>
            <pre>{err().message}</pre>
            <Show when={err().kind === "git" || err().kind === "gitTimedOut"}>
              <p class="muted">{GIT_HINT}</p>
            </Show>
          </div>
        )}
      </Show>
    </main>
  );
}
