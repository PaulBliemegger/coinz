ALTER TABLE label_rules
    ADD COLUMN mark_transfer INTEGER NOT NULL DEFAULT 0 CHECK(mark_transfer IN (0,1));
