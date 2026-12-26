CREATE TABLE app_setting(key TEXT PRIMARY KEY, value TEXT NOT NULL) STRICT;

CREATE TABLE collection(
  id INTEGER PRIMARY KEY,
  name TEXT NOT NULL,
  -- baser.ids of the Sotis database this collection came from
  source_id TEXT UNIQUE
) STRICT;

CREATE TABLE client(
  id INTEGER PRIMARY KEY,
  collection_id INTEGER NOT NULL REFERENCES collection(id) ON DELETE CASCADE,
  parent_id INTEGER REFERENCES client(id) ON DELETE SET NULL,
  is_folder INTEGER NOT NULL DEFAULT 0,
  name TEXT NOT NULL,
  sex TEXT NOT NULL DEFAULT 'unspecified',
  comment TEXT NOT NULL DEFAULT '',
  -- the moment: what the clock showed, the applied offset and the resulting UTC
  local_time TEXT,
  zone TEXT,
  offset_seconds INTEGER,
  jd_ut REAL,
  time_status TEXT NOT NULL,
  place TEXT NOT NULL DEFAULT '',
  latitude REAL,
  longitude REAL,
  -- everything else that affects the numbers of the chart
  settings TEXT NOT NULL,
  tzdb_version TEXT NOT NULL,
  engine_version TEXT NOT NULL,
  ephemeris_version TEXT NOT NULL DEFAULT '',
  -- base.base_ids and base.ids of the Sotis record
  source_db TEXT,
  source_record TEXT,
  user_edited INTEGER NOT NULL DEFAULT 0,
  deleted INTEGER NOT NULL DEFAULT 0,
  UNIQUE(source_db, source_record)
) STRICT;
CREATE INDEX client_collection ON client(collection_id, parent_id);

-- Every distinct content of a Sotis record ever seen, exactly as it was in the source.
CREATE TABLE source_version(
  id INTEGER PRIMARY KEY,
  client_id INTEGER NOT NULL REFERENCES client(id) ON DELETE CASCADE,
  file TEXT NOT NULL,
  -- 'accepted', 'pending' (waits for the user) or 'rejected'
  state TEXT NOT NULL CHECK(state IN ('accepted', 'pending', 'rejected')),
  time_confirmed INTEGER NOT NULL DEFAULT 0,
  name TEXT NOT NULL,
  sex INTEGER,
  comment TEXT NOT NULL,
  place TEXT NOT NULL,
  jd REAL,
  gmt REAL,
  latitude REAL,
  longitude REAL,
  parent TEXT NOT NULL
) STRICT;
CREATE INDEX source_version_client ON source_version(client_id);
