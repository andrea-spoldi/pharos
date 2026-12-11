import { fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { commands, type ErrorKind } from "../bindings";
import { Onboarding } from "./Onboarding";

vi.mock("../bindings", () => ({
  commands: { gitVersion: vi.fn(), addSource: vi.fn(), bundledPlatform: vi.fn(), connectBundled: vi.fn() },
}));

const ok = <T,>(data: T) => ({ status: "ok" as const, data });
const err = (kind: ErrorKind, message: string) => ({ status: "error" as const, error: { kind, message } });

const source = {
  id: 1,
  url: "/repos/platform",
  branch: "main",
  local_path: "/data/sources/1",
  synced_commit: null,
  synced_at: null,
  approved_capability_hash: null,
};

function type(name: string, value: string) {
  const input = document.querySelector<HTMLInputElement>(`input[name=${name}]`)!;
  fireEvent.input(input, { target: { value } });
}

describe("Onboarding", () => {
  beforeEach(() => {
    vi.mocked(commands.gitVersion).mockReset().mockResolvedValue(ok("git version 2.50.0"));
    vi.mocked(commands.addSource).mockReset();
    vi.mocked(commands.bundledPlatform).mockReset().mockResolvedValue(ok(null));
    vi.mocked(commands.connectBundled).mockReset();
  });

  it("checks git before asking for the repo", async () => {
    render(() => <Onboarding onConnected={() => {}} />);
    expect((await screen.findByTestId("git-version")).textContent).toContain("git version 2.50.0");
    expect(document.querySelector("input[name=branch]")).toHaveProperty("value", "main");
  });

  it("pre-fills url and branch", async () => {
    render(() => <Onboarding onConnected={() => {}} initialUrl="git@gitlab.acme:platform/pharos.git" initialBranch="dev" />);
    await screen.findByTestId("git-version");
    expect(document.querySelector("input[name=url]")).toHaveProperty("value", "git@gitlab.acme:platform/pharos.git");
    expect(document.querySelector("input[name=branch]")).toHaveProperty("value", "dev");
  });

  it("explains a missing git and checks again", async () => {
    vi.mocked(commands.gitVersion).mockResolvedValueOnce(err("gitMissing", "git is not installed"));
    render(() => <Onboarding onConnected={() => {}} />);
    expect(await screen.findByText("git was not found")).toBeTruthy();
    expect(document.querySelector("form")).toBeNull();

    fireEvent.click(screen.getByText("Check again"));
    expect(await screen.findByTestId("git-version")).toBeTruthy();
    expect(commands.gitVersion).toHaveBeenCalledTimes(2);
  });

  it("connects only once a URL is entered", async () => {
    const onConnected = vi.fn();
    vi.mocked(commands.addSource).mockResolvedValue(ok(source));
    render(() => <Onboarding onConnected={onConnected} />);
    await screen.findByTestId("git-version");

    const connect = screen.getByText("Connect") as HTMLButtonElement;
    expect(connect.disabled).toBe(true);

    type("url", "/repos/platform");
    type("branch", "release");
    fireEvent.click(connect);

    await waitFor(() => expect(onConnected).toHaveBeenCalledWith(source));
    expect(commands.addSource).toHaveBeenCalledWith("/repos/platform", "release");
  });

  it("shows git's error and lets the user retry", async () => {
    vi.mocked(commands.addSource).mockResolvedValue(
      err("git", "`git clone` failed: fatal: repository '/nope' does not exist"),
    );
    render(() => <Onboarding onConnected={() => {}} />);
    await screen.findByTestId("git-version");

    type("url", "/nope");
    fireEvent.click(screen.getByText("Connect"));

    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("git could not clone the repository");
    expect(alert.textContent).toContain("repository '/nope' does not exist");
    expect((screen.getByText("Connect") as HTMLButtonElement).disabled).toBe(false);
  });

  describe("with a built-in repo", () => {
    const acme = { name: "Acme Pharos", url: "git@gitlab.acme:platform/pharos.git", branch: "main" };
    const connect = () => screen.getByRole("button", { name: "Connect" }) as HTMLButtonElement;

    beforeEach(() => {
      vi.mocked(commands.bundledPlatform).mockResolvedValue(ok(acme));
    });

    it("offers the built-in repo in one click", async () => {
      const onConnected = vi.fn();
      vi.mocked(commands.connectBundled).mockResolvedValue(ok(source));
      render(() => <Onboarding onConnected={onConnected} />);
      expect(await screen.findByRole("heading", { name: "Acme Pharos" })).toBeTruthy();
      expect(screen.getByText("Your platform team set this app up to use:")).toBeTruthy();
      expect(screen.getByText(acme.url)).toBeTruthy();
      expect(document.querySelector("input[name=url]")).toBeNull();

      fireEvent.click(connect());
      await waitFor(() => expect(onConnected).toHaveBeenCalledWith(source));
      expect(commands.connectBundled).toHaveBeenCalledTimes(1);
      expect(commands.connectBundled).toHaveBeenCalledWith();
      expect(commands.addSource).not.toHaveBeenCalled();
    });

    it("connects once even when clicked twice", async () => {
      let resolve!: (v: ReturnType<typeof ok<typeof source>>) => void;
      vi.mocked(commands.connectBundled).mockReturnValue(new Promise((r) => (resolve = r)));
      render(() => <Onboarding onConnected={() => {}} />);
      await screen.findByRole("heading", { name: "Acme Pharos" });
      fireEvent.click(connect());
      fireEvent.click(screen.getByRole("button", { name: /Cloning/ }));
      resolve(ok(source));
      await waitFor(() => expect(commands.connectBundled).toHaveBeenCalledTimes(1));
    });

    it("shows clone errors and Connect retries", async () => {
      vi.mocked(commands.connectBundled).mockResolvedValue(err("git", "Host key verification failed."));
      render(() => <Onboarding onConnected={() => {}} />);
      await screen.findByRole("heading", { name: "Acme Pharos" });
      fireEvent.click(connect());
      const alert = await screen.findByRole("alert");
      expect(alert.textContent).toContain("git could not clone the repository");
      expect(alert.textContent).toContain("Host key verification failed.");
      expect(alert.textContent).toContain("connect to the host once from a terminal");
      await waitFor(() => expect(connect().disabled).toBe(false));
      fireEvent.click(connect());
      await waitFor(() => expect(commands.connectBundled).toHaveBeenCalledTimes(2));
    });

    it("switches to a different repo", async () => {
      vi.mocked(commands.addSource).mockResolvedValue(ok(source));
      render(() => <Onboarding onConnected={() => {}} />);
      await screen.findByRole("heading", { name: "Acme Pharos" });
      fireEvent.click(screen.getByRole("button", { name: "Use a different repo…" }));
      expect(document.querySelector("input[name=url]")).toHaveProperty("value", "");
      type("url", "/repos/team");
      fireEvent.click(connect());
      await waitFor(() => expect(commands.addSource).toHaveBeenCalledWith("/repos/team", "main"));
      expect(commands.connectBundled).not.toHaveBeenCalled();
    });

    it("opens the form pre-filled after leaving another repo", async () => {
      render(() => <Onboarding onConnected={() => {}} initialUrl="/repos/team" initialBranch="dev" />);
      await screen.findByTestId("git-version");
      await waitFor(() => expect(document.querySelector("input[name=url]")).toHaveProperty("value", "/repos/team"));
      expect(screen.queryByRole("heading", { name: "Acme Pharos" })).toBeNull();
    });

    it("stays one-click after leaving the built-in repo", async () => {
      render(() => <Onboarding onConnected={() => {}} initialUrl={acme.url} initialBranch="main" />);
      expect(await screen.findByRole("heading", { name: "Acme Pharos" })).toBeTruthy();
      expect(document.querySelector("input[name=url]")).toBeNull();
    });

    it("goes back to the built-in repo from the form", async () => {
      vi.mocked(commands.connectBundled).mockResolvedValue(ok(source));
      render(() => <Onboarding onConnected={() => {}} />);
      await screen.findByRole("heading", { name: "Acme Pharos" });
      fireEvent.click(screen.getByRole("button", { name: "Use a different repo…" }));
      fireEvent.click(screen.getByRole("button", { name: "Use the built-in repo" }));
      expect(screen.getByRole("heading", { name: "Acme Pharos" })).toBeTruthy();
      fireEvent.click(connect());
      await waitFor(() => expect(commands.connectBundled).toHaveBeenCalledTimes(1));
    });

    it("offers the built-in repo after leaving another repo", async () => {
      render(() => <Onboarding onConnected={() => {}} initialUrl="/repos/team" />);
      fireEvent.click(await screen.findByRole("button", { name: "Use the built-in repo" }));
      expect(screen.getByRole("heading", { name: "Acme Pharos" })).toBeTruthy();
      expect(document.querySelector("input[name=url]")).toBeNull();
    });

    it("falls back to the form when the build has no repo", async () => {
      vi.mocked(commands.bundledPlatform).mockResolvedValue(ok(null));
      render(() => <Onboarding onConnected={() => {}} />);
      expect(await screen.findByRole("heading", { name: "Connect your platform repo" })).toBeTruthy();
      await screen.findByTestId("git-version");
      expect(document.querySelector("input[name=url]")).not.toBeNull();
      expect(screen.queryByRole("button", { name: "Use the built-in repo" })).toBeNull();
    });

    it("falls back to the form when the call fails", async () => {
      vi.mocked(commands.bundledPlatform).mockImplementation(() => {
        throw new Error("not mocked");
      });
      render(() => <Onboarding onConnected={() => {}} />);
      await screen.findByTestId("git-version");
      expect(screen.getByRole("heading", { name: "Connect your platform repo" })).toBeTruthy();
      await waitFor(() => expect(document.querySelector("input[name=url]")).not.toBeNull());
    });
  });
});
