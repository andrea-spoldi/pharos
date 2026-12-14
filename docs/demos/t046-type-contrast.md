# Demo: T-046 type scale and contrast

The stylesheet now uses seven font sizes, as `--fs-*` tokens on `:root`. Tags, badges and counts
grow to 0.75rem. Unavailable sections in Customize stay readable: their titles turn muted
instead of fading to 55% opacity.

## Steps

1. `npm run dev` with a synced platform repo.
2. **Sidebar:** the *Platform*/*Mine* headings and the source line under the brand are
   readable at 0.75rem. Nothing wraps or clips that didn't before, in both open and rail mode.
3. Open an entity with sections (e.g. Payment Service):
   - the chips ("Component · service", "production" with its small green dot) and the
     "Always shown" tags on About and Ownership & relations are a touch larger and still on one line;
   - card headings match the other card titles (1rem).
4. Click **Customize**:
   - the title reads at Title size and the scope and preset labels are 0.75rem;
   - the **New** and **Needs approval** badges are larger and still sit on the title line;
   - an **unavailable** section (one whose needs aren't met) shows a muted title and description
     at full opacity, readable against white. Its switch is still disabled.
5. Open a dialog (e.g. **New dashboard**): its title is the same size as other section titles.
6. Repeat steps 3–4 in dark mode (Settings → Appearance).
