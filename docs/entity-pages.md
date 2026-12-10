# Entity pages

Every catalog entity gets a page with a fixed **baseline**: About, and Ownership & relations.
A platform team adds **sections** below it with `EntityPage` templates. Sections are ordinary
widgets that get the entity's fields and annotations. Each developer picks which sections they
see, and **sections that are off don't run**: no calls, no commands, no approval prompts.

The example repo ships one: `examples/platform-repo/entity-pages/component.yaml`.

## Writing a page

Pages live under `spec.entityPages` in `pharos.yaml` (default `entity-pages/`).

```yaml
apiVersion: pharos.io/v1alpha1
kind: EntityPage
metadata:
  name: component
spec:
  for: { kind: component, type: service }       # type is optional
  sections:
    - id: pipelines
      title: CI/CD
      group: Delivery                            # groups the switches in Customize
      description: Recent pipelines on the default branch.
      widget: entity-pipelines                   # any widget in widgets/
      width: 7                                   # 1..12 columns, default 12
      when: { annotation: gitlab.com/project-id } # optional: only for entities that have it
      default: on                                # on | off, default off
  presets:
    - { id: developer, title: Developer, description: "CI/CD, Kubernetes, docs and APIs", sections: [pipelines, pods, docs, api] }
```

- **Matching:** `for.kind` and `for.type` are compared ignoring case. A page with a `type` wins
  over one without, and a typed page never matches another type. There is at most one page per
  kind and type.
- **Layout:** sections keep the template's order and width. A section that can't share its row
  with the next one stretches to finish it, and so does the last one, so turning sections on and
  off never leaves holes. Below 900px everything is one column. There is no dragging or
  reordering in v1.
- **Choices are per page**, not per kind. A typed page and an untyped page for the same kind have
  separate choices.

## Templating: `entity` and `annotations`

Only inside a widget that runs as a section:

- `{{ entity.<field> }}`: `name`, `namespace`, `kind`, `ref`, `title`, `owner`, `system`,
  `lifecycle`, `type`. `owner` and `system` are full refs. An unknown field is `unknown-entity-field`.
- `{{ annotations.<full key> }}`: the whole annotation key, dots and slashes included. Only the first
  dot separates the namespace: `{{ annotations.gitlab.com/project-id }}`.

On a dashboard such a widget can't run ("`{{ entity.name }}` is only available on entity pages"),
and lint warns (`entity-template-on-dashboard`, also through containers).

**Catalog values never widen a permission.** Catalog files come from many service repos and are
reviewed less than widget manifests. So a catalog value can fill a URL's path or query, a header
value, a command argument, or a file `glob`. It can never fill a URL's scheme or host, a
command's executable, or a file source's `path`. Lint rejects those: `invalid-url` ("scheme and
host must be literal"), `invalid-executable`, and `template-not-allowed` for a path. That keeps
every approval about something a platform reviewer wrote. At run time:

- **URLs:** values are percent-encoded, and `.`/`..` segments are refused.
- **Globs:** values are escaped and may not be empty, `.`, `..` or contain a slash.
- **Command arguments:** values may not start an argument with `-`.

So `entity-docs` in the example reads `path: ../../docs/components/` with
`glob: "{{ entity.name }}.md"`.

## Availability

A section is **available** on an entity when every annotation it needs is present and non-empty.
That covers `when.annotation` plus every `{{ annotations.… }}` its widget uses. It also needs
every optional field its widget uses (`title`, `owner`, `system`, `lifecycle`, `type`).
An unavailable section is greyed out in Customize with the reason, for example "Not available: add
the `acme.dev/cost-center` annotation to this component", and never runs.

## Presets

Presets are named starting points shown at the top of Customize. Choosing one writes every section
of the page, on or off, into the scope selected under *Apply to*. A preset shows as selected when
the user's choices equal its sections. That includes sections unavailable on this entity, so
"On-call" stays "On-call" on a component without a PagerDuty annotation. Otherwise **Custom** is
shown. Lint checks preset ids are unique and name existing sections.

## Preferences and "my team"

`pharos.yaml` can name the user's team:

```yaml
spec:
  catalog:
    team: "{{ user.team }}"     # exactly one user input
  inputs:
    team: { type: enum, from: catalog/teams/, field: metadata.name, required: true, label: Your team }
```

An entity is **mine** when its owner is that team. Each user's choices are stored locally, never in
the repo, in layers. For each section, the first layer that says something wins:

1. **Only {name}**: an exception for one entity;
2. **Components my team owns** or **Other teams' components**: whichever applies to the entity;
3. **All components**;
4. the template's `default`.

Only switched sections are stored, so a section the platform team adds later follows its default.
Once a user has opened Customize on a page, a section added to that page later shows **New** in the
drawer until they open Customize again (on any entity with that page). Saving under *All
components* also clears that section from the team scopes. Without a team, only *All components*
and *Only {name}* are offered.

## Approval

Widgets used only by sections that nobody has turned on are not asked about at sync. The sync
review lists them as "used only by entity sections you haven't turned on". Turning such a section
on shows the usual **Needs approval** card inside it, with what the widget may do and an
**Approve** button. One approval covers every entity that uses the widget.

## Lint codes

| Code | Meaning |
|---|---|
| `invalid-name` | A page's `metadata.name` isn't a valid name |
| `duplicate-name`, `duplicate-entity-page` | Two pages with one name, or for the same kind and type |
| `unknown-entity-kind` | `for.kind` isn't a catalog kind |
| `duplicate-section`, `duplicate-preset` | Ids repeat |
| `unknown-widget` | A section names a widget that doesn't exist |
| `invalid-section-widget` | A container, or a widget with an input a section can never fill |
| `invalid-width` | Width outside 1..12 |
| `empty-annotation`, `invalid-annotation-key` | A bad `when.annotation` |
| `unknown-section` | A preset names a section the page doesn't declare |
| `invalid-url`, `invalid-executable`, `template-not-allowed` | A template in a URL scheme or host, an executable, or a file path |
| `unknown-entity-field` | `{{ entity.<field> }}` names a field that doesn't exist |
| `entity-template-on-dashboard` | A dashboard places a widget that needs an entity (warning) |
| `invalid-catalog-team` | `spec.catalog.team` isn't exactly one `{{ user.<key> }}` naming a declared input |
