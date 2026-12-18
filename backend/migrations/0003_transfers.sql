ALTER TABLE transactions ADD COLUMN is_transfer INTEGER NOT NULL DEFAULT 0 CHECK(is_transfer IN (0,1));

CREATE VIEW reportable_transactions AS SELECT * FROM transactions WHERE is_transfer=0;

CREATE TRIGGER track_transfer_edits AFTER UPDATE OF is_transfer ON transactions
WHEN OLD.is_transfer <> NEW.is_transfer BEGIN
    UPDATE transactions SET revision=revision+1 WHERE id=NEW.id AND user_id=NEW.user_id;
END;
