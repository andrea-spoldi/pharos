# Demo: example catalog in Backstage format (T-033c)

The example platform repo now holds a Backstage catalog, and column paths can reach keys that contain dots.

## CLI

1. Lint the example:

   ```sh
   cargo run -q -p pharos-cli -- lint examples/platform-repo
   ```

   Expected: `12 widgets, 3 dashboards, 11 catalog files: 0 errors, 0 warnings` (since T-038: `19 widgets, 3 dashboards, 11 catalog files, 1 entity page: 0 errors, 0 warnings`).
2. List the catalog:

   ```sh
   cargo run -q -p pharos-cli -- catalog ls examples/platform-repo
   ```

   Expected: 14 entities (3 components, 2 APIs, 2 systems, 2 groups, 4 users, 1 resource).
3. Show one entity:

   ```sh
   cargo run -q -p pharos-cli -- catalog show examples/platform-repo component:payment-service
   ```

   Expected:
   - its Repository and Runbook links;
   - its relations: owner payments-team, system payments, depends on postgres-payments, and provides/consumes APIs.

   `show` does not print annotations. The Team Directory's Slack and On-call columns below are where annotations show up.
4. Break a rows path:
   1. In a scratch copy of the repo, set a widget's `rows:` to `items[a.b`.
   2. Run lint.

   Expected: `invalid-rows-path` with `unclosed \`[\``.

## In the app (`npm run dev`)

1. Connect to (or re-sync) a clone of `examples/platform-repo`.
   - The two widget manifests changed version, but their capabilities are unchanged.
2. **Home → Service Catalog** shows 3 rows: ledger, notification-service and payment-service.
   - Columns: Service, Description, Type, Lifecycle, Owner, System.
   - `ledger` shows `experimental`.
3. **Team Directory** shows payments-team and platform-team.
   - Columns: Display name, Slack (`payments-team` / `platform-team`), On-call (`@payments-oncall` / `@platform-oncall`) and Email.
4. **Settings → Your team** still lists payments-team and platform-team.
5. **On-call overview** (the composite) shows the new service catalog columns.
