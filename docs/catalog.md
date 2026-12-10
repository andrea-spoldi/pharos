# The catalog

Pharos reads a software catalog from the platform repo and shows it in the app: explorer pages
per kind, an entity page per entity, and a team page per group. The format is Backstage's, so
existing `catalog-info.yaml` files work unchanged and teams can move to or from Backstage freely.

## Where it lives

- Every `*.yaml` / `*.yml` file under `spec.catalog.path` in `pharos.yaml` (default `catalog/`).
- Files may hold several documents separated by `---`.
- A document with `apiVersion`, `kind` and `metadata.name` whose `apiVersion` isn't a Backstage
  one is skipped: it is plain data that widgets can still read with a `file` source. Anything
  without that envelope (a list, a mapping without those keys) is a `catalog-shape` error.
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

Every reference is normalised to `kind:namespace/name`, lowercase. A reference without a
namespace takes the namespace of the entity it appears in (`default` unless set). Each field has
Backstage's default kind:

- `spec.owner` → group;
- `spec.system` → system;
- `spec.domain` → domain;
- `providesApis` / `consumesApis` → api;
- `spec.memberOf`, `spec.parent` and `spec.children` → group;
- `spec.subcomponentOf` → component.

`dependsOn` must name its kind (`resource:postgres-payments`, `component:ledger`). Relations are
computed both ways: `ownedBy`/`ownerOf`, `partOf`/`hasPart`, `providesApi`/`apiProvidedBy`,
`consumesApi`/`apiConsumedBy`, `dependsOn`/`dependencyOf`, `memberOf`/`hasMember`,
`childOf`/`parentOf`.

## Field paths

Widget columns and `rows` reach into entities with dot paths. A `[...]` segment holds one
literal key, dots and slashes included: `metadata.annotations[slack.com/channel]`. Lint rejects
a path that doesn't parse (`invalid-field`, `invalid-rows-path`). A path that parses but matches
nothing leaves the cell empty.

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

Both recipes write each file to a temporary name and keep it only when the download worked, so a
service without `catalog-info.yaml` never leaves an empty file behind (that would be a
`catalog-shape` error and block the sync).

GitLab CI, in the platform repo. `CATALOG_TOKEN` must read every service repo and push here, so
use a **group** access token (or a bot user's token) with `read_repository`, `write_repository`
and `api`, not a project access token:

```yaml
collect-catalog:
  rules: [{ if: '$CI_PIPELINE_SOURCE == "schedule"' }]
  image: { name: alpine/git, entrypoint: [""] }
  script:
    - apk add --no-cache curl jq
    - git checkout -B catalog/collect
    - mkdir -p catalog/services
    - |
      for project in acme/payment-service acme/ledger acme/notification-service; do
        name=$(basename "$project")
        if curl -sf --header "PRIVATE-TOKEN: $CATALOG_TOKEN" -o /tmp/entity.yaml \
          "$CI_API_V4_URL/projects/$(printf %s "$project" | jq -sRr @uri)/repository/files/catalog-info.yaml/raw?ref=main"; then
          mv /tmp/entity.yaml "catalog/services/$name.yaml"
        else
          echo "skip $project (no catalog-info.yaml)"
        fi
      done
    - git add catalog && git diff --cached --quiet && exit 0
    - 'git -c user.name=catalog-bot -c user.email=catalog-bot@acme.dev commit -m "catalog: collect catalog-info.yaml"'
    - 'git push -f "https://oauth2:$CATALOG_TOKEN@$CI_SERVER_HOST/$CI_PROJECT_PATH.git" catalog/collect -o merge_request.create -o merge_request.target=main -o merge_request.title="Collect catalog-info.yaml"'
```

GitLab runs merge-request pipelines for the pushed branch as usual, so `pharos lint` checks it.

GitHub Actions. `CATALOG_TOKEN` must read the service repos and open the PR: use a fine-grained
token or a GitHub App token, not `GITHUB_TOKEN`, because a PR opened with `GITHUB_TOKEN` doesn't
start other workflows, so `pharos lint` would never run on it:

```yaml
name: collect-catalog
on: { schedule: [{ cron: "0 6 * * 1-5" }], workflow_dispatch: {} }
permissions: { contents: write, pull-requests: write }
jobs:
  collect:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - env: { GH_TOKEN: "${{ secrets.CATALOG_TOKEN }}" }
        run: |
          mkdir -p catalog/services
          for repo in acme/payment-service acme/ledger acme/notification-service; do
            if gh api "repos/$repo/contents/catalog-info.yaml" -H "Accept: application/vnd.github.raw" > /tmp/entity.yaml; then
              mv /tmp/entity.yaml "catalog/services/${repo#*/}.yaml"
            else
              echo "skip $repo"
            fi
          done
      - uses: peter-evans/create-pull-request@v7
        with:
          token: ${{ secrets.CATALOG_TOKEN }}
          branch: catalog/collect
          title: Collect catalog-info.yaml
          commit-message: "catalog: collect catalog-info.yaml"
```
