# The catalog

Pharos reads a software catalog from the platform repo and shows it in the app: explorer pages
per kind, an entity page per entity, and a team page per group. The format is Backstage's, so
existing `catalog-info.yaml` files work unchanged and teams can move to or from Backstage freely.

## Where it lives

- Every `*.yaml` / `*.yml` file under `spec.catalog.path` in `pharos.yaml` (default `catalog/`).
- Files may hold several documents separated by `---`.
- A document whose `apiVersion` isn't a Backstage one is skipped: it is plain data that widgets
  can still read with a `file` source.
- Limits: 1 MB per file, 5,000 entities per repo. Catalog files symlinked out of the repo are not read.

## Format

```yaml
apiVersion: backstage.io/v1alpha1        # or backstage.io/v1beta1
kind: Component                          # Component, API, System, Domain, Group, User, Resource
metadata:
  name: payment-service                  # ^[A-Za-z0-9]+([-_.][A-Za-z0-9]+)*$, at most 63 chars
  title: Payment Service
  description: Handles card and SEPA payments
  tags: [java, payments]
  annotations:
    gitlab.com/project-id: "4242"
    backstage.io/kubernetes-id: payment-service
  links:
    - { url: https://runbooks.acme.dev/payment-service, title: Runbook }
spec:
  type: service
  lifecycle: production
  owner: payments-team                   # a Group by default
  system: payments
  providesApis: [payments-api]
  consumesApis: [notifications-api]
  dependsOn: [resource:postgres-payments]
```

`Location` and `Template` aren't supported. They get a warning and are ignored.

## References

Every reference is normalised to `kind:namespace/name`, lowercase, with namespace `default`.
Each field has Backstage's default kind:

- `spec.owner` → group;
- `spec.system` → system;
- `spec.domain` → domain;
- `providesApis` / `consumesApis` → api;
- `spec.memberOf` → group.

`dependsOn` must name its kind (`resource:postgres-payments`, `component:ledger`). Relations are
computed both ways: `ownedBy`/`ownerOf`, `partOf`/`hasPart`, `providesApi`/`apiProvidedBy`,
`consumesApi`/`apiConsumedBy`, `dependsOn`/`dependencyOf`, `memberOf`/`hasMember`.

## Field paths

Widget columns and `rows` reach into entities with dot paths. A `[...]` segment holds one
literal key, dots and slashes included: `metadata.annotations[slack.com/channel]`. A path
that doesn't parse selects nothing and leaves the cell empty.

## Lint

`pharos lint <repo>` checks the catalog with everything else. Structural problems are
errors, which block a sync. Dangling relations from `dependsOn`, `providesApis` and
`consumesApis` are warnings.

| Code | Meaning |
|---|---|
| `catalog-shape` | Not a mapping with `apiVersion`, `kind` and `metadata.name` |
| `catalog-unsupported-kind` | `Location`, `Template` or an unknown kind (warning; ignored) |
| `catalog-invalid-name` | `metadata.name` or `namespace` breaks the name rule |
| `catalog-missing-field` | A required `spec` field is missing (for example `lifecycle`, or an API's `definition`) |
| `catalog-invalid-ref` | A reference doesn't parse |
| `catalog-dangling-ref` | A structural reference (owner, system, …) names an entity that isn't in the catalog |
| `catalog-external-ref` | A `dependsOn` or API reference names an entity that isn't in the catalog (warning) |
| `catalog-duplicate` | Two documents define the same entity |
| `catalog-too-large` / `catalog-too-many` | Over 1 MB in one file, or over 5,000 entities |
| `catalog-symlink-escape` | A catalog file links outside the repo |

The CLI can also inspect the catalog:

```sh
pharos catalog ls examples/platform-repo
pharos catalog show examples/platform-repo payment-service     # a bare name or a full ref
```

## Collecting `catalog-info.yaml` from service repos

Pharos reads only the platform repo; it never fetches from service repos. If your services keep
their own `catalog-info.yaml`, collect them with a scheduled CI job that copies each file into
`catalog/` and opens a merge request, so a person reviews catalog changes like any other change.
`pharos lint` in the platform repo's CI catches broken references before the merge.

GitLab CI, in the platform repo (needs a project access token with `read_repository` on the
service repos and `write_repository` + `api` here):

```yaml
collect-catalog:
  rules: [{ if: '$CI_PIPELINE_SOURCE == "schedule"' }]
  image: alpine/git
  script:
    - apk add --no-cache curl jq
    - git checkout -B catalog/collect
    - |
      for project in acme/payment-service acme/ledger acme/notification-service; do
        name=$(basename "$project")
        curl -sf --header "PRIVATE-TOKEN: $CATALOG_TOKEN" \
          "$CI_API_V4_URL/projects/$(printf %s "$project" | jq -sRr @uri)/repository/files/catalog-info.yaml/raw?ref=main" \
          -o "catalog/services/$name.yaml" || echo "skip $project (no catalog-info.yaml)"
      done
    - git add catalog && git diff --cached --quiet && exit 0
    - git -c user.name=catalog-bot -c user.email=catalog-bot@acme.dev commit -m "catalog: collect catalog-info.yaml"
    - git push -f "https://oauth2:$CATALOG_TOKEN@$CI_SERVER_HOST/$CI_PROJECT_PATH.git" catalog/collect
      -o merge_request.create -o merge_request.target=main -o merge_request.title="Collect catalog-info.yaml"
```

GitHub Actions (needs a token that can read the service repos; `GITHUB_TOKEN` opens the PR):

```yaml
name: collect-catalog
on: { schedule: [{ cron: "0 6 * * 1-5" }], workflow_dispatch: {} }
permissions: { contents: write, pull-requests: write }
jobs:
  collect:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - env: { GH_TOKEN: "${{ secrets.CATALOG_READ_TOKEN }}" }
        run: |
          for repo in acme/payment-service acme/ledger acme/notification-service; do
            gh api "repos/$repo/contents/catalog-info.yaml" -H "Accept: application/vnd.github.raw" \
              > "catalog/services/${repo#*/}.yaml" || echo "skip $repo"
          done
      - uses: peter-evans/create-pull-request@v7
        with: { branch: catalog/collect, title: "Collect catalog-info.yaml", commit-message: "catalog: collect catalog-info.yaml" }
```
