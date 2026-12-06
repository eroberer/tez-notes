-- Tez database schema, version 1.
-- Times are Unix milliseconds. `position` columns hold ordering keys from
-- tez_text::key_between and are compared byte-wise.

CREATE TABLE settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE notebooks (
    id          INTEGER PRIMARY KEY,
    name        TEXT    NOT NULL,
    pinned      INTEGER NOT NULL DEFAULT 0,
    collapsed   INTEGER NOT NULL DEFAULT 0,
    position    TEXT    NOT NULL,
    created_at  INTEGER NOT NULL,
    deleted_at  INTEGER
);

CREATE TABLE pages (
    id           INTEGER PRIMARY KEY,
    notebook_id  INTEGER NOT NULL REFERENCES notebooks(id) ON DELETE CASCADE,
    title        TEXT    NOT NULL,
    kind         TEXT    NOT NULL DEFAULT 'rich' CHECK (kind IN ('rich', 'plain')),
    body         TEXT    NOT NULL DEFAULT '',   -- Markdown for rich pages, plain text otherwise
    pinned       INTEGER NOT NULL DEFAULT 0,
    position     TEXT    NOT NULL,
    created_at   INTEGER NOT NULL,
    updated_at   INTEGER NOT NULL,
    deleted_at   INTEGER
);
CREATE INDEX pages_by_notebook ON pages(notebook_id, position);

CREATE TABLE links (
    source_page_id  INTEGER NOT NULL REFERENCES pages(id) ON DELETE CASCADE,
    target_page_id  INTEGER REFERENCES pages(id) ON DELETE SET NULL,
    target_title    TEXT    NOT NULL,
    context         TEXT    NOT NULL
);
CREATE INDEX links_by_target ON links(target_page_id);
CREATE INDEX links_by_source ON links(source_page_id);

CREATE TABLE attachments (
    id           INTEGER PRIMARY KEY,
    page_id      INTEGER REFERENCES pages(id) ON DELETE CASCADE,
    card_id      INTEGER REFERENCES cards(id) ON DELETE CASCADE,
    file_name    TEXT    NOT NULL,
    stored_name  TEXT    NOT NULL,   -- file name inside the attachments folder
    size         INTEGER NOT NULL,
    created_at   INTEGER NOT NULL
);

CREATE TABLE boards (
    id          INTEGER PRIMARY KEY,
    name        TEXT    NOT NULL,
    pinned      INTEGER NOT NULL DEFAULT 0,
    position    TEXT    NOT NULL,
    created_at  INTEGER NOT NULL,
    deleted_at  INTEGER
);

CREATE TABLE columns (
    id        INTEGER PRIMARY KEY,
    board_id  INTEGER NOT NULL REFERENCES boards(id) ON DELETE CASCADE,
    name      TEXT    NOT NULL,
    position  TEXT    NOT NULL
);
CREATE INDEX columns_by_board ON columns(board_id, position);

CREATE TABLE cards (
    id                     INTEGER PRIMARY KEY,
    column_id              INTEGER NOT NULL REFERENCES columns(id) ON DELETE CASCADE,
    title                  TEXT    NOT NULL,
    description            TEXT    NOT NULL DEFAULT '' CHECK (length(description) <= 280),
    alarm_at               INTEGER,
    alarm_ack_at           INTEGER,
    position               TEXT    NOT NULL,
    archived_at            INTEGER,
    archived_from_column   INTEGER,
    created_at             INTEGER NOT NULL,
    updated_at             INTEGER NOT NULL
);
CREATE INDEX cards_by_column ON cards(column_id, position);
CREATE INDEX cards_by_alarm ON cards(alarm_at) WHERE alarm_at IS NOT NULL AND alarm_ack_at IS NULL;

CREATE TABLE card_pages (
    card_id  INTEGER NOT NULL REFERENCES cards(id) ON DELETE CASCADE,
    page_id  INTEGER NOT NULL REFERENCES pages(id) ON DELETE CASCADE,
    PRIMARY KEY (card_id, page_id)
);

-- Search index. Text is stored already folded (tez_text::fold), so Turkish
-- I/ı/İ/i and accents match each other.
CREATE VIRTUAL TABLE search_index USING fts5(
    kind UNINDEXED,     -- 'page' or 'card'
    ref_id UNINDEXED,
    title,
    body,
    tokenize = 'unicode61 remove_diacritics 2'
);
