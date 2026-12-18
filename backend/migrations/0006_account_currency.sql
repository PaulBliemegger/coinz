ALTER TABLE users ADD COLUMN currency TEXT NOT NULL DEFAULT 'EUR'
    CHECK (currency IN ('EUR','USD','GBP','CHF'));
ALTER TABLE users ADD COLUMN currency_locked INTEGER NOT NULL DEFAULT 0
    CHECK (currency_locked IN (0,1));

UPDATE users SET currency_locked=1 WHERE
    EXISTS (SELECT 1 FROM transactions WHERE user_id=users.id) OR
    EXISTS (SELECT 1 FROM budget_months WHERE user_id=users.id) OR
    EXISTS (SELECT 1 FROM import_batches WHERE user_id=users.id);

-- A deletion or replacement must never reopen the currency choice.
CREATE TRIGGER lock_entry_currency AFTER INSERT ON transactions BEGIN
    UPDATE users SET currency_locked=1 WHERE id=NEW.user_id AND currency_locked=0;
END;
CREATE TRIGGER lock_budget_currency AFTER INSERT ON budget_months BEGIN
    UPDATE users SET currency_locked=1 WHERE id=NEW.user_id AND currency_locked=0;
END;
CREATE TRIGGER lock_import_currency AFTER INSERT ON import_batches BEGIN
    UPDATE users SET currency_locked=1 WHERE id=NEW.user_id AND currency_locked=0;
END;
