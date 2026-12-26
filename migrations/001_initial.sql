-- Every timestamp is an INTEGER of microseconds since the Unix epoch, in UTC.

CREATE TABLE invite_codes (
    id              TEXT PRIMARY KEY,
    code            TEXT NOT NULL,
    -- Upper-cased, separators stripped: what redemption matches on.
    code_normalized TEXT NOT NULL UNIQUE CHECK (length(code_normalized) >= 6),
    note            TEXT,
    max_uses        INTEGER CHECK (max_uses IS NULL OR max_uses > 0),
    uses            INTEGER NOT NULL DEFAULT 0 CHECK (uses >= 0),
    expires_at      INTEGER,
    revoked_at      INTEGER,
    created_at      INTEGER NOT NULL
) STRICT;

CREATE TABLE users (
    id             TEXT PRIMARY KEY,
    username       TEXT NOT NULL UNIQUE
                   CHECK (username = lower(username) AND length(username) BETWEEN 3 AND 32),
    password_hash  TEXT NOT NULL,
    invite_code_id TEXT REFERENCES invite_codes (id) ON DELETE SET NULL,
    created_at     INTEGER NOT NULL
) STRICT;

-- Only a hash of each session token is stored, so a leaked database or backup
-- does not hand out live sessions.
CREATE TABLE sessions (
    token_hash BLOB PRIMARY KEY,
    user_id    TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    expires_at INTEGER NOT NULL
) STRICT;

CREATE INDEX sessions_user_idx ON sessions (user_id);

-- The unique constraint, not application code, is what guarantees deduplication.
CREATE TABLE ingredients (
    id              TEXT PRIMARY KEY,
    user_id         TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    display_name    TEXT NOT NULL,
    normalized_name TEXT NOT NULL CHECK (length(normalized_name) > 0),
    created_at      INTEGER NOT NULL,
    UNIQUE (user_id, normalized_name)
) STRICT;

CREATE TABLE meals (
    id         TEXT PRIMARY KEY,
    user_id    TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    meal_type  TEXT NOT NULL
               CHECK (meal_type IN ('BREAKFAST', 'LUNCH', 'DINNER', 'SNACK', 'DRINK')),
    eaten_at   INTEGER NOT NULL,
    notes      TEXT,
    created_at INTEGER NOT NULL
) STRICT;

CREATE INDEX meals_user_eaten_at_idx ON meals (user_id, eaten_at DESC);

CREATE TABLE meal_ingredients (
    meal_id       TEXT NOT NULL REFERENCES meals (id) ON DELETE CASCADE,
    ingredient_id TEXT NOT NULL REFERENCES ingredients (id) ON DELETE CASCADE,
    quantity_note TEXT,
    PRIMARY KEY (meal_id, ingredient_id)
) STRICT, WITHOUT ROWID;

CREATE INDEX meal_ingredients_ingredient_idx ON meal_ingredients (ingredient_id);

-- Bristol Stool Scale: 1-2 constipated, 3-4 normal, 5-7 loose.
CREATE TABLE stool_entries (
    id           TEXT PRIMARY KEY,
    user_id      TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    occurred_at  INTEGER NOT NULL,
    bristol_type INTEGER NOT NULL CHECK (bristol_type BETWEEN 1 AND 7),
    urgency      INTEGER CHECK (urgency IS NULL OR urgency BETWEEN 1 AND 5),
    had_blood    INTEGER NOT NULL DEFAULT 0 CHECK (had_blood IN (0, 1)),
    notes        TEXT,
    created_at   INTEGER NOT NULL
) STRICT;

CREATE INDEX stool_entries_user_occurred_at_idx ON stool_entries (user_id, occurred_at DESC);

CREATE TABLE symptom_entries (
    id           TEXT PRIMARY KEY,
    user_id      TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    occurred_at  INTEGER NOT NULL,
    symptom_type TEXT NOT NULL CHECK (symptom_type IN
        ('BLOATING', 'ABDOMINAL_PAIN', 'CRAMPING', 'NAUSEA', 'HEARTBURN',
         'GAS', 'FATIGUE', 'URGENCY', 'OTHER')),
    severity     INTEGER NOT NULL CHECK (severity BETWEEN 1 AND 5),
    notes        TEXT,
    created_at   INTEGER NOT NULL
) STRICT;

CREATE INDEX symptom_entries_user_occurred_at_idx ON symptom_entries (user_id, occurred_at DESC);
