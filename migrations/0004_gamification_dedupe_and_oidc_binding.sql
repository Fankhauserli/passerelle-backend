-- Bind OIDC login state to the initiating browser cookie (login CSRF defense)
ALTER TABLE oidc_auth_states
    ADD COLUMN IF NOT EXISTS browser_binding_hash BYTEA;

-- Deduplicated, daily-capped gamification event log (prevents XP/streak replay)
CREATE TABLE IF NOT EXISTS gamification_events (
    id              BIGSERIAL PRIMARY KEY,
    user_id         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    event_type      TEXT NOT NULL,
    ref_id          TEXT,
    xp_awarded      INT NOT NULL CHECK (xp_awarded >= 0),
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_gamification_events_dedupe
    ON gamification_events(user_id, event_type, ref_id)
    WHERE ref_id IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_gamification_events_daily
    ON gamification_events(user_id, event_type, created_at);
