# Demo: T-044 errors that explain the fix

A catalog, entity or sections read that failed now says what failed in a sentence, offers the next
step (Sync now, Open Settings) and keeps the raw error folded under Details.

The real app rarely fails these reads, so the demo forces one by locking the app's database.

## Steps

1. `npm run dev`, connect a platform repo and sync once, so the catalog has entities.
2. Open **Catalog → Components**: the list shows as before.
3. Force a read failure while the app keeps running. In a terminal, run
   `sqlite3 ~/Library/Application\ Support/io.pharos.desktop/pharos.db` and then `BEGIN EXCLUSIVE;`.
   Leave that shell open: the app's reads now fail with "database is locked".
4. Open **Catalog → Components**. Expect a red notice:
   - the heading **Could not read the catalog.**;
   - the line "Sync now to read the platform repo again. If it keeps failing, check the repo in Settings.";
   - **Sync now** and **Open Settings** buttons;
   - a collapsed **Details** that shows the raw error when opened.
5. Open an entity by its route (for example from the command palette, ⌘K). Expect the same
   pattern with **Could not read this entity.**
6. Click **Open Settings**: Settings opens.
7. In the `sqlite3` shell run `ROLLBACK;`, go back to the catalog and click **Sync now**: the list
   comes back.
8. Narrow the window and repeat step 4: the buttons wrap under the sentence.
