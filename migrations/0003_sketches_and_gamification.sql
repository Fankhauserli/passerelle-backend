-- Apple Pencil Sketches, Guided Study Coach Preferences & Gamification
-- All tables are strictly scoped by user_id.

CREATE TABLE IF NOT EXISTS user_sketches (
    user_id         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    scope           TEXT NOT NULL CHECK (scope IN ('chapter', 'probetest', 'scratch')),
    item_key        TEXT NOT NULL,
    paper_style     TEXT NOT NULL DEFAULT 'dot' CHECK (paper_style IN ('blank', 'dot', 'grid', 'lined')),
    strokes_json    JSONB NOT NULL DEFAULT '[]'::jsonb,
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, scope, item_key)
);

CREATE TABLE IF NOT EXISTS user_study_prefs (
    user_id                 UUID PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    weekly_hours_goal       INT NOT NULL DEFAULT 22 CHECK (weekly_hours_goal BETWEEN 1 AND 80),
    focus_mode              TEXT NOT NULL DEFAULT 'tals_gaps' CHECK (focus_mode IN ('tals_gaps', 'balanced', 'exam_sprint')),
    daily_xp_goal           INT NOT NULL DEFAULT 200 CHECK (daily_xp_goal BETWEEN 20 AND 2000),
    onboarding_completed    BOOLEAN NOT NULL DEFAULT false,
    updated_at              TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS user_gamification (
    user_id             UUID PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    total_xp            INT NOT NULL DEFAULT 0 CHECK (total_xp >= 0),
    current_streak      INT NOT NULL DEFAULT 0 CHECK (current_streak >= 0),
    longest_streak      INT NOT NULL DEFAULT 0 CHECK (longest_streak >= 0),
    last_active_date    DATE,
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS user_daily_activity (
    user_id             UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    activity_date       DATE NOT NULL,
    xp_earned           INT NOT NULL DEFAULT 0 CHECK (xp_earned >= 0),
    minutes_studied     INT NOT NULL DEFAULT 0 CHECK (minutes_studied >= 0),
    actions_count       INT NOT NULL DEFAULT 0 CHECK (actions_count >= 0),
    PRIMARY KEY (user_id, activity_date)
);

CREATE TABLE IF NOT EXISTS user_achievements (
    user_id             UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    achievement_id      TEXT NOT NULL,
    unlocked_at         TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, achievement_id)
);
