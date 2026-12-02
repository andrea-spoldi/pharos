# T-033c: Example catalog in Backstage format (design)

Date: 2026-12-02. Task: T-033c (slice 15). Depends on T-033a (PR #26, D-047).

## Intent
`examples/platform-repo` is the repo people demo Pharos with. Its catalog is still the old `catalog.acme.dev/v1` format, so the new Backstage support (D-047) is invisible. Rewrite it in Backstage format, and keep the two catalog table widgets useful, including the team directory's "how to reach them" columns.

## Goals
- `examples/platform-repo/catalog/` in Backstage format:
  - **Components:** payment-service, notification-service, ledger.
  - **APIs:** payments-api, notifications-api.
  - **Systems:** payments, messaging.
  - **Groups:** payments-team, platform-team.
  - **Users:** 3–4.
  - **Resource:** postgres-payments.
- `payment-service` carries:
  - links for the repo and runbook;
  - the annotations `slack.com/channel`, `pharos.io/oncall`, `gitlab.com/project-id`, `backstage.io/kubernetes-id` and `pagerduty.com/service-id`.
- Groups stay in `catalog/teams/` and components in `catalog/services/`, so the Settings "Your team" picker (`from: catalog/teams/`, `field: metadata.name`) and both widget paths keep working.
- Column paths can reach keys that contain dots: `metadata.annotations[slack.com/channel]`.
- `service-catalog` columns: Service, Description, Type, Lifecycle, Owner, System.
- `team-directory` columns: Team, Display name, Slack, On-call, Email.
- `pharos lint examples/platform-repo` reports 0 errors and 0 warnings.
- A fixture with a dangling `owner` that lint reports as `catalog-dangling-ref`.

## Non-goals
- Entity pages, links rendering, the catalog index and IPC (T-033b and T-034).
- Any other path syntax: no wildcards, no filters, no quoting inside brackets.

## Approaches (picked: A)
- **A. Bracketed keys in field paths.** Chosen.
  - A small parser change in the three places that read paths. Keeps Slack and on-call in the team directory, and T-034 needs it anyway.
- **B. Drop the Slack and On-call columns until T-034.**
  - Data only, but the demo loses the team directory's point.

## Path syntax
- A path is segments separated by `.`.
- A segment may instead be written `[...]`: everything up to the next `]` is one literal key, dots and slashes included.
- A bracket segment may follow a dotted segment directly: `metadata.annotations[slack.com/channel]`.
- A bracket segment can be followed by `.next` or another `[...]`.
- Lint (`dot_path_problem`) also rejects:
  - an unclosed `[`;
  - an empty `[]`;
  - a stray `]`;
  - text glued after a `]` without a `.`.
- One parser in `pharos-manifest` is shared by lint and by the engine's enum choices (`settings.rs` `dot_path`). `app/src/views/fields.ts` `field()` mirrors it, with tests on both sides using the same cases.
- Paths without brackets behave exactly as before.

## Left to the builder
- User names and details, descriptions, API definitions (short inline OpenAPI), and which group each user belongs to.
- Where Slack and on-call live on Groups: `slack.com/channel` and `pharos.io/oncall` annotations.
- Whether the dangling-owner case goes into the existing `backstage` fixture (and its snapshot) or a new one.
- Updating any README or demo text that shows the old example format.
- The demo script: `docs/demos/slice-15-example-catalog.md`.
