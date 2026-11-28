-- Additive archive-format migration. Checkpoint v8 and engine identity are untouched.
CREATE TABLE lifecycle (
    singleton INTEGER PRIMARY KEY CHECK(singleton = 1),
    initial_json TEXT NOT NULL,
    conclusion_json TEXT
);
INSERT INTO lifecycle VALUES (1, '{"seed":null,"configuration":null,"recorded_at_tick":null,"engine_version":null}', NULL);
CREATE TRIGGER lifecycle_no_reopen BEFORE UPDATE ON lifecycle
WHEN OLD.conclusion_json IS NOT NULL
BEGIN SELECT RAISE(ABORT, 'world is permanently concluded'); END;
CREATE TRIGGER lifecycle_no_delete BEFORE DELETE ON lifecycle
BEGIN SELECT RAISE(ABORT, 'world lifecycle cannot be deleted'); END;
CREATE TRIGGER batches_no_append_after_conclusion BEFORE INSERT ON batches
WHEN (SELECT conclusion_json FROM lifecycle WHERE singleton=1) IS NOT NULL
BEGIN SELECT RAISE(ABORT, 'world is permanently concluded'); END;
PRAGMA user_version = 2;
