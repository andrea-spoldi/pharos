-- EntityPage manifests at sources.synced_commit (T-036b), replaced like dashboard_templates
-- by every applied sync.
CREATE TABLE entity_pages (
    source_id INTEGER NOT NULL REFERENCES sources (id) ON DELETE CASCADE,
    name      TEXT NOT NULL,
    file      TEXT NOT NULL,  -- repo-relative
    manifest  TEXT NOT NULL,  -- JSON
    PRIMARY KEY (source_id, name)
);
