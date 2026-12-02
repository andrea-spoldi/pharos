-- The software catalog at sources.synced_commit (T-033b). Rebuilt in full by every applied
-- sync; JSON columns hold serde_json strings.
CREATE TABLE catalog_entities (
    source_id   INTEGER NOT NULL REFERENCES sources (id) ON DELETE CASCADE,
    ref         TEXT NOT NULL,  -- kind:namespace/name, lowercase
    kind        TEXT NOT NULL,
    namespace   TEXT NOT NULL,
    name        TEXT NOT NULL,
    title       TEXT,
    description TEXT,
    owner_ref   TEXT,
    system_ref  TEXT,
    lifecycle   TEXT,
    type        TEXT,
    tags        TEXT NOT NULL,  -- JSON array of strings
    annotations TEXT NOT NULL,  -- JSON object
    links       TEXT NOT NULL,  -- JSON array of {url, title}
    document    TEXT NOT NULL,  -- the whole descriptor as JSON
    file        TEXT NOT NULL,  -- repo-relative
    PRIMARY KEY (source_id, ref)
);

-- Both directions of every relation, including to targets outside the catalog.
CREATE TABLE catalog_relations (
    source_id  INTEGER NOT NULL REFERENCES sources (id) ON DELETE CASCADE,
    source_ref TEXT NOT NULL,
    type       TEXT NOT NULL,  -- camelCase RelationType, e.g. ownedBy
    target_ref TEXT NOT NULL,
    PRIMARY KEY (source_id, source_ref, type, target_ref)
);
