# Demo: catalog index, name rule and bare names (T-033b)

The app now stores the catalog of the last applied sync and reports catalog changes in the sync review. Entity names follow Backstage's rule, and `pharos catalog show` takes a bare name.

## CLI

1. Show an entity by bare name:

   ```sh
   cargo run -q -p pharos-cli -- catalog show examples/platform-repo payment-service
   ```

   Expected: the same output as `component:payment-service`, starting with `component:default/payment-service`.
2. Unknown name:

   ```sh
   cargo run -q -p pharos-cli -- catalog show examples/platform-repo nobody; echo "exit $?"
   ```

   Expected: `error: no entity named \`nobody\``, `exit 1`.
3. Ambiguous name:
   1. In a scratch copy of the example (`cp -R examples/platform-repo /tmp/pharos-demo`), add `catalog/services/payments.yaml`, a Component named `payments` (the System `payments` already exists):

      ```yaml
      apiVersion: backstage.io/v1alpha1
      kind: Component
      metadata: { name: payments }
      spec: { type: service, lifecycle: production, owner: payments-team }
      ```

   2. Run `cargo run -q -p pharos-cli -- catalog show /tmp/pharos-demo payments; echo "exit $?"`.

   Expected: `error: \`payments\` matches several entities: component:default/payments, system:default/payments; use kind:namespace/name`, `exit 2`.
4. Bad name: in the scratch copy, rename that component to `bad..name` and run `cargo run -q -p pharos-cli -- lint /tmp/pharos-demo`.

   Expected: `catalog/services/payments.yaml: metadata.name: \`bad..name\` is not a valid name … [catalog-invalid-name]`, and lint exits 1.

## In the app (`npm run dev`)

1. Connect to a git clone of `examples/platform-repo` (or sync an existing connection).
   - Existing install: the first sync after upgrading fills the new index. With the same commit and unchanged capabilities it applies without asking, and the changelog shows **Catalog: added** with the 14 entity refs.
2. In the clone you connected to, edit `catalog/services/ledger.yaml` (change `description`), commit, and click **Sync now**.

   Expected: the changelog (or the review, if capabilities changed) lists **Catalog: changed component:default/ledger**. Widgets and dashboards show "no changes".
3. Optional, if devtools are available in the dev build (right-click → Inspect), run this in the console:

   ```js
   await window.__TAURI_INTERNALS__.invoke("list_entities", { filter: {} })
   ```

   Expected: 14 summaries sorted by `ref`.

   `await window.__TAURI_INTERNALS__.invoke("get_entity", { entityRef: "component:ledger" })` returns the ledger with its relations.

   Without devtools, the IPC is covered by the engine tests (`crates/pharos-engine/tests/catalog.rs`). T-034 is its first UI user.
