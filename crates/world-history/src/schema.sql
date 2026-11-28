CREATE TABLE archive_meta (
    singleton INTEGER PRIMARY KEY CHECK(singleton = 1),
    world_id TEXT NOT NULL, timeline_id TEXT NOT NULL, engine_id TEXT NOT NULL,
    start_tick INTEGER NOT NULL, origin TEXT NOT NULL
);
CREATE TABLE batches (
    seq INTEGER PRIMARY KEY CHECK(seq >= 0), tick INTEGER NOT NULL,
    digest TEXT NOT NULL, event_count INTEGER NOT NULL
);
CREATE TABLE events (
    seq INTEGER NOT NULL REFERENCES batches(seq), ordinal INTEGER NOT NULL,
    tick INTEGER NOT NULL, kind TEXT NOT NULL, subject_id TEXT NOT NULL,
    payload_version INTEGER NOT NULL, source TEXT NOT NULL, payload TEXT NOT NULL,
    PRIMARY KEY(seq, ordinal)
);
CREATE INDEX events_subject ON events(subject_id, seq, ordinal);
CREATE INDEX events_tick ON events(tick, seq, ordinal);
CREATE TRIGGER events_no_update BEFORE UPDATE ON events BEGIN SELECT RAISE(ABORT, 'immutable history event'); END;
CREATE TRIGGER events_no_delete BEFORE DELETE ON events BEGIN SELECT RAISE(ABORT, 'immutable history event'); END;
CREATE TABLE individuals (
    id TEXT PRIMARY KEY, first_seq INTEGER NOT NULL,
    initial_payload TEXT NOT NULL
);
CREATE TABLE parentage (
    child_id TEXT NOT NULL REFERENCES individuals(id), role TEXT NOT NULL,
    parent_id TEXT NOT NULL, PRIMARY KEY(child_id, role)
);
CREATE INDEX parentage_parent ON parentage(parent_id, child_id);
CREATE TABLE checkpoints (
    file TEXT PRIMARY KEY, seq INTEGER NOT NULL REFERENCES batches(seq),
    tick INTEGER NOT NULL, sha256 TEXT NOT NULL, batch_digest TEXT NOT NULL
);
PRAGMA user_version = 1;
