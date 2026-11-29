-- Social protocol 1. Vital payloads and their original table are unchanged.
CREATE TABLE social_events (
 seq INTEGER NOT NULL REFERENCES batches(seq), ordinal INTEGER NOT NULL,
 tick INTEGER NOT NULL, kind TEXT NOT NULL, payload_version INTEGER NOT NULL,
 source TEXT NOT NULL, payload TEXT NOT NULL, PRIMARY KEY(seq,ordinal)
);
CREATE INDEX social_kind ON social_events(kind,seq,ordinal);
CREATE INDEX social_tick ON social_events(tick,seq,ordinal);
CREATE TRIGGER social_no_update BEFORE UPDATE ON social_events BEGIN SELECT RAISE(ABORT,'immutable social event'); END;
CREATE TRIGGER social_no_delete BEFORE DELETE ON social_events BEGIN SELECT RAISE(ABORT,'immutable social event'); END;
CREATE TRIGGER social_position_unique BEFORE INSERT ON social_events
WHEN EXISTS(SELECT 1 FROM events WHERE seq=NEW.seq AND ordinal=NEW.ordinal)
BEGIN SELECT RAISE(ABORT,'duplicate event position'); END;
CREATE TRIGGER vital_position_unique BEFORE INSERT ON events
WHEN EXISTS(SELECT 1 FROM social_events WHERE seq=NEW.seq AND ordinal=NEW.ordinal)
BEGIN SELECT RAISE(ABORT,'duplicate event position'); END;
CREATE TRIGGER social_concluded BEFORE INSERT ON social_events
WHEN (SELECT conclusion_json FROM lifecycle WHERE singleton=1) IS NOT NULL
BEGIN SELECT RAISE(ABORT,'world is permanently concluded'); END;
CREATE TABLE social_parties (
 seq INTEGER NOT NULL, ordinal INTEGER NOT NULL, scope TEXT NOT NULL,
 id TEXT NOT NULL, role TEXT NOT NULL, PRIMARY KEY(seq,ordinal,scope,id,role),
 FOREIGN KEY(seq,ordinal) REFERENCES social_events(seq,ordinal)
);
CREATE INDEX social_party_history ON social_parties(scope,id,seq,ordinal);
CREATE TABLE communities (
 id TEXT PRIMARY KEY, first_seq INTEGER NOT NULL, first_ordinal INTEGER NOT NULL,
 FOREIGN KEY(first_seq,first_ordinal) REFERENCES social_events(seq,ordinal)
);
PRAGMA user_version=3;
