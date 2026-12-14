# Demo — T-042: Customize chooses the scope before a preset

From the T-039 UI review (P1): a preset saves at once into the scope picked under "Apply to", so
"Apply to" now comes first. The Customize button and its tooltip also read correctly.

## Setup
1. `npm run dev` with the example platform repo connected and synced (`examples/platform-repo`).
2. Settings → **Your team**: `payments-team` (the payment service's owner), so the page counts as yours.

## Steps
1. Catalog → Components → **Payment Service**.
   - Hover **Customize**: the tooltip reads "Your team owns this: showing your view for your team's
     components".
   - With VoiceOver on (⌘F5), focus **Customize**: it is announced as "Customize 4 on" (with a space;
     the number is whatever is on).
2. Click **Customize**. The drawer lists, top to bottom: **Apply to**, **Start from a preset**,
   **Always shown**, then the section groups.
3. Under Apply to pick **Only Payment Service**, then pick the **On-call** preset.
   - Close and reopen Customize: the tooltip now reads "Showing your view for Payment Service only".
   - Open another component owned by your team: its sections are unchanged.
4. Under Apply to pick **Components my team owns** (this removes the exception) and close.

## Expected
- The scope is visible and chosen before any preset can be clicked.
- No tooltip says "your my team's".
