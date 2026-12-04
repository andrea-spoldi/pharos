-- Personal section choices (T-037a). Each map holds only the sections the user switched,
-- `{section id: bool}`, so a section the platform adds later follows its default.
CREATE TABLE entity_view_prefs (
    source_id INTEGER NOT NULL REFERENCES sources (id) ON DELETE CASCADE,
    page      TEXT NOT NULL,  -- EntityPage metadata.name
    scope     TEXT NOT NULL CHECK (scope IN ('mine', 'others', 'all')),
    enabled   TEXT NOT NULL,  -- JSON object
    PRIMARY KEY (source_id, page, scope)
);

-- "Only this one": choices for a single entity on one page, over the scopes. Keyed by page
-- too, so an entity that moves to another page doesn't carry its choices there.
CREATE TABLE entity_view_overrides (
    source_id  INTEGER NOT NULL REFERENCES sources (id) ON DELETE CASCADE,
    page       TEXT NOT NULL,
    entity_ref TEXT NOT NULL,
    enabled    TEXT NOT NULL,  -- JSON object
    PRIMARY KEY (source_id, page, entity_ref)
);

-- Section ids present when the user last opened Customize for a page; no row means never.
CREATE TABLE entity_view_seen (
    source_id INTEGER NOT NULL REFERENCES sources (id) ON DELETE CASCADE,
    page      TEXT NOT NULL,
    seen      TEXT NOT NULL,  -- JSON array
    PRIMARY KEY (source_id, page)
);
