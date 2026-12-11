import { createEffect, createMemo, createSignal, createUniqueId, For, Show } from "solid-js";
import { type PaletteItem, rankPalette } from "../palette";
import { Dialog } from "./Dialog";

/** Singular kind names for a row; unknown kinds show as written. */
const KIND: Record<string, string> = {
  component: "Component",
  api: "API",
  system: "System",
  domain: "Domain",
  resource: "Resource",
  group: "Team",
  user: "User",
};

const rowLabel = (i: PaletteItem) => (i.type === "entity" ? (i.title ?? i.name) : i.label);
const rowKind = (i: PaletteItem) =>
  i.type === "entity" ? (KIND[i.kind] ?? i.kind) : i.type === "dashboard" ? "Dashboard" : "Action";

/**
 * Cmd/Ctrl+K palette (T-012): a combobox over catalog entities, dashboards and actions, ranked by
 * `rankPalette`. Arrows move the active row (wrapping), Enter or a click picks it and closes,
 * Escape closes (Dialog). The search starts empty on every open.
 */
export function CommandPalette(props: {
  open: boolean;
  onClose: () => void;
  items: PaletteItem[];
  recent: string[];
  onPick: (item: PaletteItem) => void;
}) {
  const id = createUniqueId();
  const [query, setQuery] = createSignal("");
  const [cursor, setCursor] = createSignal(0);
  let input: HTMLInputElement | undefined;

  createEffect(() => {
    if (props.open) (setQuery(""), setCursor(0));
  });

  const rows = createMemo(() => rankPalette(query(), props.items, props.recent));
  // Clamped, so a refetch that shrinks the list never leaves the highlight past the end.
  const active = () => Math.min(cursor(), rows().length - 1);
  const optionId = (n: number) => `${id}-opt-${n}`;

  const pick = (item: PaletteItem) => {
    // Close first so focus is back on the opener before a picked action opens its own dialog.
    props.onClose();
    props.onPick(item);
  };

  const onKey = (e: KeyboardEvent) => {
    const n = rows().length;
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      if (n === 0) return;
      const step = e.key === "ArrowDown" ? 1 : -1;
      setCursor((Math.max(active(), 0) + step + n) % n);
      document.getElementById(optionId(active()))?.scrollIntoView?.({ block: "nearest" });
    } else if (e.key === "Enter") {
      e.preventDefault();
      const item = rows()[active()];
      if (item) pick(item);
    }
  };

  return (
    <Dialog
      title="Command palette"
      open={props.open}
      onClose={props.onClose}
      hideTitle
      class="palette"
      initialFocus={() => input}
    >
      <input
        ref={input}
        class="palette-input"
        type="text"
        role="combobox"
        aria-expanded={rows().length > 0}
        aria-controls={`${id}-list`}
        aria-autocomplete="list"
        aria-activedescendant={active() >= 0 ? optionId(active()) : undefined}
        placeholder="Jump to a service, dashboard or action…"
        autocomplete="off"
        spellcheck={false}
        value={query()}
        onInput={(e) => {
          setQuery(e.currentTarget.value);
          setCursor(0);
        }}
        onKeyDown={onKey}
      />
      <Show when={rows().length > 0} fallback={<p class="muted palette-empty">No matches</p>}>
        <ul class="palette-list plain" role="listbox" id={`${id}-list`} aria-label="Results">
          <For each={rows()}>
            {(item, n) => (
              <li
                id={optionId(n())}
                role="option"
                class="palette-row"
                aria-selected={n() === active()}
                onMouseMove={() => setCursor(n())}
                onClick={() => pick(item)}
              >
                <span class="palette-label">{rowLabel(item)}</span>
                <span class="palette-meta">
                  <Show when={item.type === "entity" && props.recent.includes(item.ref)}>
                    <span class="palette-tag">recent</span>
                  </Show>
                  <Show when={item.type === "entity" && item.mine}>
                    <span class="palette-tag">yours</span>
                  </Show>
                  <span class="palette-kind">{rowKind(item)}</span>
                </span>
              </li>
            )}
          </For>
        </ul>
      </Show>
      <p class="muted palette-hint" aria-hidden="true">
        ↑↓ move · ↵ open · esc close
      </p>
    </Dialog>
  );
}
