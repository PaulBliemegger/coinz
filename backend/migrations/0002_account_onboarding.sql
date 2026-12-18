CREATE TABLE account_onboarding (
    user_id TEXT PRIMARY KEY NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    step TEXT NOT NULL CHECK (step IN ('appearance', 'settings', 'starters', 'restored', 'complete')),
    deferred INTEGER NOT NULL CHECK (deferred IN (0, 1)),
    palette TEXT CHECK (palette IN ('sage', 'slate', 'lavender', 'sand', 'clay'))
);
