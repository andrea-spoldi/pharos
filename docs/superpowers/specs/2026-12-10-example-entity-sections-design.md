# T-038 — Example entity sections, docs, slice 16 demo

Slice 16's last task. Parent design: `docs/superpowers/specs/2026-12-01-catalog-entity-pages-design.md`
(T-037 section). Mockup: `Pharos — entity page with personal sections.html` (repo root, untracked).

## Why

Slice 16 works but nothing in the example repo uses it, so nobody can see it without a scratch
repo. This ships a realistic entity page, documents how platform teams write one, and records the
demo that proves the slice end to end.

## Goals

1. **Example page** `examples/platform-repo/entity-pages/component.yaml`, `for: { kind: component,
   type: service }`, sections in this order (copy from the mockup):

   | id | title | group | widget | width | when | default |
   |---|---|---|---|---|---|---|
   | pipelines | CI/CD | Delivery | entity-pipelines | 7 | gitlab.com/project-id | on |
   | pods | Kubernetes | Delivery | entity-pods | 5 | backstage.io/kubernetes-id | on |
   | docs | Docs | Docs & API | entity-docs | 7 | — | on |
   | api | Provided APIs | Docs & API | entity-apis | 5 | — | on |
   | logs | Logs | Operations | entity-logs | 12 | — | off |
   | incidents | Incidents | Operations | entity-incidents | 12 | pagerduty.com/service-id | off |
   | cost | Cost | Cost | entity-cost | 12 | acme.dev/cost-center | off |

   Presets: `ownership` (none), `developer` (pipelines, pods, docs, api), `oncall` (incidents,
   logs, pods), with the parent spec's titles and descriptions.
2. **Seven widgets** in `widgets/`:
   - `entity-pipelines`: http GitLab `/api/v4/projects/{{ annotations.gitlab.com/project-id }}/pipelines`,
     `GITLAB_TOKEN`, table.
   - `entity-pods`: command `kubectl get pods -l app={{ annotations.backstage.io/kubernetes-id }} -o json`,
     `rows: items`, table.
   - `entity-docs`: file `path: ../../docs/components/`, `glob: "{{ entity.name }}.md"` (catalog
     values may only fill a glob, D-051), markdown. Add `docs/components/payment-service.md`.
   - `entity-apis`: file over `../../catalog/apis/`, table of name, description, version-free
     columns. A plain list: filtering to this entity's APIs isn't possible yet.
   - `entity-logs`: http `https://loki.acme.dev/loki/api/v1/query_range?query=…{{ entity.name }}…`
     with `LOKI_TOKEN` (new secret in `pharos.yaml`).
   - `entity-incidents`: http PagerDuty incidents for `{{ annotations.pagerduty.com/service-id }}`
     with `PAGERDUTY_TOKEN` (new secret).
   - `entity-cost`: http `https://finops.acme.dev/api/v1/cost?center={{ annotations.acme.dev/cost-center }}`
     (call: an http source instead of the mockup's `aws ce`, which needs date args we can't
     template; the demo only needs it unavailable).
3. **Docs:** `docs/catalog.md` (Backstage format, discovery, refs, limits, lint codes, CI recipe
   for collecting `catalog-info.yaml`) and `docs/entity-pages.md` (EntityPage authoring, `entity`
   / `annotations` namespaces and the host/executable rule, availability, presets, preferences and
   "my team", Customize, approval when turned on). README links both.
4. **Demo** `docs/demos/slice-16-entity-sections.md` per the parent spec's demo script.

## Constraints

- **Engine tests stay independent of the example page** (call): `Fixture::new` copies the example
  repo without `entity-pages/` and `widgets/entity-*`, because tests write their own service
  pages (a second page for the same kind and type is a lint error) and the new widgets would join
  every test's sync approvals. `Fixture::full()` copies everything, for one new test.
- Lint on the example prints `19 widgets, 3 dashboards, 11 catalog files, 1 entity page: 0 errors,
  0 warnings`. Update the CLI test and the slice-15 demo that quote the old line.
- No engine or app behaviour changes.

## Approaches

One sensible way. Alternatives rejected: shipping the page untyped (`kind: component` only) still
clashes with test fixtures' untyped page; renaming every test page would churn 4 test files for no
behavioural gain.
