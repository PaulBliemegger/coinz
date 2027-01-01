-- Replace the column constraint in place so classification IDs and references survive.
ALTER TABLE classifications ADD COLUMN expanded_color TEXT NOT NULL DEFAULT 'sage'
 CHECK(expanded_color IN ('sage','clay','sand','lavender','blue')
    OR (kind = 'label' AND expanded_color IN ('rose','berry','orchid','indigo','sky','teal','mint','olive','amber','copper')));
UPDATE classifications SET expanded_color = color;
ALTER TABLE classifications DROP COLUMN color;
ALTER TABLE classifications RENAME COLUMN expanded_color TO color;
