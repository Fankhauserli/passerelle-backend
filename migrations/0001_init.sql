-- Passerelle 2027 Platform — Initial PostgreSQL Schema
-- Runtime embedded via sqlx::migrate!("./migrations")

CREATE EXTENSION IF NOT EXISTS pgcrypto;

-- ---------------------------------------------------------------------------
-- 1. Auth, Users & Sessions
-- ---------------------------------------------------------------------------

CREATE TABLE users (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    zitadel_sub     TEXT NOT NULL UNIQUE,
    email           TEXT,
    display_name    TEXT,
    preferred_lang  TEXT NOT NULL DEFAULT 'de' CHECK (preferred_lang IN ('de', 'en')),
    theme           TEXT NOT NULL DEFAULT 'system' CHECK (theme IN ('light', 'dark', 'system')),
    roles           TEXT[] NOT NULL DEFAULT '{}',
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_login_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE sessions (
    id                  UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    token_hash          BYTEA NOT NULL UNIQUE,        -- SHA-256 of opaque CSPRNG cookie value
    user_id             UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    zitadel_sub         TEXT NOT NULL,
    roles               TEXT[] NOT NULL DEFAULT '{}',
    csrf_secret_hash    BYTEA,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    rotated_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at          TIMESTAMPTZ NOT NULL,
    last_seen_at        TIMESTAMPTZ NOT NULL DEFAULT now(),
    user_agent_hash     BYTEA,
    revoked_at          TIMESTAMPTZ
);
CREATE INDEX idx_sessions_user_id ON sessions(user_id);
CREATE INDEX idx_sessions_expires_at ON sessions(expires_at);

CREATE TABLE oidc_auth_states (
    state_hash      BYTEA PRIMARY KEY,                -- SHA-256 of OAuth `state`
    nonce           TEXT NOT NULL,
    pkce_verifier   TEXT NOT NULL,                    -- kept server-side only (BFF flow)
    return_to       TEXT NOT NULL DEFAULT '/',        -- validated same-origin relative path
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at      TIMESTAMPTZ NOT NULL,             -- short TTL: 5 minutes
    consumed_at     TIMESTAMPTZ                       -- single-use atomic UPDATE ... WHERE consumed_at IS NULL
);
CREATE INDEX idx_oidc_states_expires_at ON oidc_auth_states(expires_at);

-- ---------------------------------------------------------------------------
-- 2. Synced Vault Content (Global, Read-Only to Learners)
-- ---------------------------------------------------------------------------

CREATE TABLE subjects (
    slug                TEXT PRIMARY KEY,
    folder_name         TEXT NOT NULL UNIQUE,
    name                TEXT NOT NULL,
    pruefungsbereich    TEXT NOT NULL,
    sort_order          SMALLINT NOT NULL,
    accent_token        TEXT NOT NULL,
    bm_gap_summary      TEXT NOT NULL,
    tals_weight_pct     SMALLINT NOT NULL,
    target_grade_range  TEXT,
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE documents (
    slug                TEXT PRIMARY KEY,
    vault_path          TEXT NOT NULL UNIQUE,
    doc_type            TEXT NOT NULL CHECK (doc_type IN ('dashboard','moc','chapter','probetest','podcast','template','bundle','welcome')),
    subject_slug        TEXT REFERENCES subjects(slug),
    chapter_number      SMALLINT,
    title               TEXT NOT NULL,
    bm_gap              TEXT CHECK (bm_gap IS NULL OR bm_gap IN ('niedrig','mittel','hoch','sehr hoch')),
    estimated_hours     NUMERIC(5,2),
    tags                TEXT[] NOT NULL DEFAULT '{}',
    aliases             TEXT[] NOT NULL DEFAULT '{}',
    frontmatter_json    JSONB NOT NULL DEFAULT '{}'::jsonb,
    body_markdown       TEXT NOT NULL,
    plain_text          TEXT NOT NULL,
    toc_json            JSONB NOT NULL DEFAULT '[]'::jsonb,
    outgoing_links      TEXT[] NOT NULL DEFAULT '{}',
    embedded_media      TEXT[] NOT NULL DEFAULT '{}',
    include_in_search   BOOLEAN NOT NULL DEFAULT true,
    content_hash        TEXT NOT NULL,
    search_vector       TSVECTOR,
    synced_at           TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE OR REPLACE FUNCTION documents_search_vector_trigger() RETURNS trigger AS $$
BEGIN
    NEW.search_vector :=
        setweight(to_tsvector('german', coalesce(NEW.title, '')), 'A') ||
        setweight(to_tsvector('german', coalesce(array_to_string(NEW.tags, ' '), '')), 'B') ||
        setweight(to_tsvector('german', coalesce(NEW.plain_text, '')), 'C');
    RETURN NEW;
END
$$ LANGUAGE plpgsql;

CREATE TRIGGER trg_documents_search_vector
    BEFORE INSERT OR UPDATE OF title, tags, plain_text
    ON documents
    FOR EACH ROW
    EXECUTE FUNCTION documents_search_vector_trigger();

CREATE INDEX idx_documents_type_subject ON documents(doc_type, subject_slug, chapter_number);
CREATE INDEX idx_documents_search ON documents USING GIN(search_vector) WHERE include_in_search = true;
CREATE INDEX idx_documents_tags ON documents USING GIN(tags);

CREATE TABLE chapter_objectives (
    id                  UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    document_slug       TEXT NOT NULL REFERENCES documents(slug) ON DELETE CASCADE,
    stable_key          TEXT NOT NULL,
    section_heading     TEXT NOT NULL,
    text                TEXT NOT NULL,
    sort_order          SMALLINT NOT NULL,
    UNIQUE (document_slug, stable_key)
);

CREATE TABLE probetest_meta (
    document_slug       TEXT PRIMARY KEY REFERENCES documents(slug) ON DELETE CASCADE,
    pruefungsbereich    TEXT NOT NULL,
    written_minutes     SMALLINT NOT NULL,
    written_max_points  NUMERIC(5,2),
    has_oral            BOOLEAN NOT NULL DEFAULT false,
    oral_prep_minutes   SMALLINT,
    oral_exam_minutes   SMALLINT,
    sections_json       JSONB NOT NULL DEFAULT '[]'::jsonb,
    allowed_aids_json   JSONB NOT NULL DEFAULT '[]'::jsonb,
    sort_order          SMALLINT NOT NULL
);

CREATE TABLE media_assets (
    filename            TEXT PRIMARY KEY,
    media_type          TEXT NOT NULL CHECK (media_type IN ('audio','image')),
    category            TEXT,
    mime_type           TEXT NOT NULL,
    byte_size           BIGINT NOT NULL CHECK (byte_size >= 0),
    sha256_hex          TEXT NOT NULL,
    storage_rel_path    TEXT NOT NULL UNIQUE,
    subject_slug        TEXT REFERENCES subjects(slug),
    title               TEXT,
    duration_seconds    INTEGER,
    width_px            INTEGER,
    height_px           INTEGER,
    linked_doc_slugs    TEXT[] NOT NULL DEFAULT '{}',
    synced_at           TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE podcast_episodes (
    slug                TEXT PRIMARY KEY REFERENCES documents(slug) ON DELETE CASCADE,
    episode_code        TEXT NOT NULL UNIQUE,
    subject_slug        TEXT REFERENCES subjects(slug),
    title               TEXT NOT NULL,
    audio_filename      TEXT NOT NULL REFERENCES media_assets(filename),
    turn_count          INTEGER NOT NULL DEFAULT 0,
    word_count          INTEGER NOT NULL DEFAULT 0,
    duration_seconds    INTEGER,
    covered_chapters    TEXT[] NOT NULL DEFAULT '{}',
    transcript_json     JSONB NOT NULL DEFAULT '[]'::jsonb,
    search_vector       TSVECTOR,
    synced_at           TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_podcast_search ON podcast_episodes USING GIN(search_vector);

CREATE TABLE vault_flashcards (
    id                  UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    document_slug       TEXT NOT NULL REFERENCES documents(slug) ON DELETE CASCADE,
    stable_key          TEXT NOT NULL,
    subject_slug        TEXT REFERENCES subjects(slug),
    front_markdown      TEXT NOT NULL,
    back_markdown       TEXT NOT NULL,
    sort_order          SMALLINT NOT NULL,
    UNIQUE (document_slug, stable_key)
);

CREATE TABLE schedule_weeks (
    id                  UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    phase_number        SMALLINT NOT NULL,
    phase_name          TEXT NOT NULL,
    week_range_label    TEXT NOT NULL,
    sort_order          SMALLINT NOT NULL UNIQUE,
    payload_json        JSONB NOT NULL
);

CREATE TABLE milestone_templates (
    milestone_key       TEXT PRIMARY KEY,
    title               TEXT NOT NULL,
    target_label        TEXT,
    due_date            DATE,
    sort_order          SMALLINT NOT NULL
);

-- ---------------------------------------------------------------------------
-- 3. User-Scoped Study State (Strictly Filtered by user_id)
-- ---------------------------------------------------------------------------

CREATE TABLE user_document_progress (
    user_id             UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    document_slug       TEXT NOT NULL REFERENCES documents(slug) ON DELETE CASCADE,
    status              TEXT NOT NULL DEFAULT 'offen' CHECK (status IN ('offen','in_arbeit','wiederholen','gemeistert')),
    scroll_pct          NUMERIC(5,2) NOT NULL DEFAULT 0,
    last_opened_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    completed_at        TIMESTAMPTZ,
    PRIMARY KEY (user_id, document_slug)
);

CREATE TABLE user_objective_checks (
    user_id             UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    objective_id        UUID NOT NULL REFERENCES chapter_objectives(id) ON DELETE CASCADE,
    checked             BOOLEAN NOT NULL DEFAULT false,
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, objective_id)
);

CREATE TABLE user_milestones (
    id                  UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id             UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    milestone_key       TEXT,
    title               TEXT NOT NULL,
    target_label        TEXT,
    due_date            DATE,
    completed           BOOLEAN NOT NULL DEFAULT false,
    completed_at        TIMESTAMPTZ,
    sort_order          SMALLINT NOT NULL DEFAULT 100,
    UNIQUE (user_id, milestone_key)
);

CREATE TABLE user_flashcards (
    id                  UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id             UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    vault_flashcard_id  UUID REFERENCES vault_flashcards(id) ON DELETE CASCADE,
    subject_slug        TEXT REFERENCES subjects(slug),
    document_slug       TEXT REFERENCES documents(slug) ON DELETE SET NULL,
    front_markdown      TEXT NOT NULL,
    back_markdown       TEXT NOT NULL,
    is_custom           BOOLEAN NOT NULL DEFAULT false,
    repetitions         INTEGER NOT NULL DEFAULT 0,
    interval_days       INTEGER NOT NULL DEFAULT 0,
    ease_factor         NUMERIC(4,2) NOT NULL DEFAULT 2.50 CHECK (ease_factor >= 1.30),
    lapses              INTEGER NOT NULL DEFAULT 0,
    due_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_reviewed_at    TIMESTAMPTZ,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (user_id, vault_flashcard_id)
);
CREATE INDEX idx_user_flashcards_due ON user_flashcards(user_id, due_at);

CREATE TABLE flashcard_review_logs (
    id                  BIGSERIAL PRIMARY KEY,
    user_id             UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    user_flashcard_id   UUID NOT NULL REFERENCES user_flashcards(id) ON DELETE CASCADE,
    rating              SMALLINT NOT NULL CHECK (rating IN (1, 3, 4, 5)),
    prev_interval_days  INTEGER NOT NULL,
    new_interval_days   INTEGER NOT NULL,
    prev_ease_factor    NUMERIC(4,2) NOT NULL,
    new_ease_factor     NUMERIC(4,2) NOT NULL,
    reviewed_at         TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE user_notes (
    id                  UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id             UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    document_slug       TEXT NOT NULL REFERENCES documents(slug) ON DELETE CASCADE,
    body_markdown       TEXT NOT NULL DEFAULT '',
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (user_id, document_slug)
);

CREATE TABLE fehlerprotokoll_entries (
    id                      UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id                 UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    occurred_on             DATE NOT NULL DEFAULT CURRENT_DATE,
    subject_slug            TEXT NOT NULL REFERENCES subjects(slug),
    document_slug           TEXT REFERENCES documents(slug) ON DELETE SET NULL,
    probetest_attempt_id    UUID,
    task_ref                TEXT NOT NULL,
    error_category          TEXT NOT NULL CHECK (error_category IN ('wissensluecke','fluechtigkeit','zeit','lesefehler')),
    what_went_wrong         TEXT NOT NULL,
    correct_principle       TEXT NOT NULL,
    resolved                BOOLEAN NOT NULL DEFAULT false,
    resolved_at             TIMESTAMPTZ,
    created_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at              TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_fehler_user_subject ON fehlerprotokoll_entries(user_id, subject_slug, resolved);

CREATE TABLE lektuere_books (
    id                  UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id             UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    subject_slug        TEXT NOT NULL CHECK (subject_slug IN ('deutsch','englisch')),
    title               TEXT NOT NULL,
    author              TEXT NOT NULL,
    year                TEXT,
    epoch               TEXT,
    genre               TEXT,
    status              TEXT NOT NULL DEFAULT 'offen' CHECK (status IN ('offen','lesen','fertig','wiederholen')),
    pages_read          INTEGER NOT NULL DEFAULT 0 CHECK (pages_read >= 0),
    pages_total         INTEGER CHECK (pages_total IS NULL OR pages_total > 0),
    historical_context  TEXT NOT NULL DEFAULT '',
    summary_markdown    TEXT NOT NULL DEFAULT '',
    characters_markdown TEXT NOT NULL DEFAULT '',
    themes_markdown     TEXT NOT NULL DEFAULT '',
    style_markdown      TEXT NOT NULL DEFAULT '',
    quotes_json         JSONB NOT NULL DEFAULT '[]'::jsonb,
    oral_questions_json JSONB NOT NULL DEFAULT '[]'::jsonb,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE wochenreviews (
    id                  UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id             UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    iso_year            SMALLINT NOT NULL,
    iso_week            SMALLINT NOT NULL CHECK (iso_week BETWEEN 1 AND 53),
    hours_logged        NUMERIC(5,2) NOT NULL DEFAULT 0,
    hours_target        NUMERIC(5,2) NOT NULL DEFAULT 22,
    pages_read          INTEGER NOT NULL DEFAULT 0,
    completed_chapters  TEXT[] NOT NULL DEFAULT '{}',
    went_well           TEXT NOT NULL DEFAULT '',
    hurdles             TEXT NOT NULL DEFAULT '',
    priorities_json     JSONB NOT NULL DEFAULT '{}'::jsonb,
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (user_id, iso_year, iso_week)
);

CREATE TABLE probetest_attempts (
    id                  UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id             UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    document_slug       TEXT NOT NULL REFERENCES probetest_meta(document_slug) ON DELETE CASCADE,
    started_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    completed_at        TIMESTAMPTZ,
    elapsed_seconds     INTEGER NOT NULL DEFAULT 0,
    section_scores_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    written_points      NUMERIC(5,2),
    written_max_points  NUMERIC(5,2),
    written_grade       NUMERIC(2,1) CHECK (written_grade IS NULL OR (written_grade >= 1.0 AND written_grade <= 6.0)),
    oral_grade          NUMERIC(2,1) CHECK (oral_grade IS NULL OR (oral_grade >= 1.0 AND oral_grade <= 6.0)),
    final_grade         NUMERIC(2,1) CHECK (final_grade IS NULL OR (final_grade >= 1.0 AND final_grade <= 6.0)),
    notes               TEXT NOT NULL DEFAULT ''
);
ALTER TABLE fehlerprotokoll_entries
    ADD CONSTRAINT fk_fehler_attempt
    FOREIGN KEY (probetest_attempt_id) REFERENCES probetest_attempts(id) ON DELETE SET NULL;

CREATE TABLE user_podcast_progress (
    user_id             UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    episode_slug        TEXT NOT NULL REFERENCES podcast_episodes(slug) ON DELETE CASCADE,
    position_seconds    INTEGER NOT NULL DEFAULT 0 CHECK (position_seconds >= 0),
    duration_seconds    INTEGER,
    playback_rate       NUMERIC(3,2) NOT NULL DEFAULT 1.00,
    completed           BOOLEAN NOT NULL DEFAULT false,
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, episode_slug)
);

CREATE TABLE sync_audit_log (
    id                  BIGSERIAL PRIMARY KEY,
    started_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    finished_at         TIMESTAMPTZ,
    sync_kind           TEXT NOT NULL CHECK (sync_kind IN ('content','media')),
    items_upserted      INTEGER NOT NULL DEFAULT 0,
    items_unchanged     INTEGER NOT NULL DEFAULT 0,
    items_deleted       INTEGER NOT NULL DEFAULT 0,
    status              TEXT NOT NULL CHECK (status IN ('running','ok','error')),
    error_message       TEXT
);
