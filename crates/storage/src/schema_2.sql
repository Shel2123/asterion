-- Records of a level can go by date instead of by name; the choice belongs to the level.
ALTER TABLE collection ADD COLUMN sort_by_date INTEGER NOT NULL DEFAULT 0;
ALTER TABLE client ADD COLUMN sort_by_date INTEGER NOT NULL DEFAULT 0;
-- Identifiers given at the first export to Sotis, so the next export repeats them.
ALTER TABLE collection ADD COLUMN exchange_id TEXT;
ALTER TABLE client ADD COLUMN exchange_id TEXT;
CREATE UNIQUE INDEX collection_exchange ON collection(exchange_id);
CREATE UNIQUE INDEX client_exchange ON client(exchange_id);
