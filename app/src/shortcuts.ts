/**
 * Global shortcuts (Cmd/Ctrl+\\ sidebar, Cmd/Ctrl+K palette) must not steal keys from a text
 * field or fire behind an open dialog.
 */
export function shortcutBlocked(e: KeyboardEvent): boolean {
  const t = e.target;
  if (t instanceof Element && t.closest("input, textarea, select, [contenteditable]")) return true;
  return document.querySelector('dialog[open], [role="dialog"]') !== null;
}
