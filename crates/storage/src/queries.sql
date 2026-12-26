-- name: GetSetting :one
SELECT value FROM app_setting WHERE key = ?;

-- name: SetSetting :exec
INSERT INTO app_setting(key, value) VALUES (?, ?)
ON CONFLICT(key) DO UPDATE SET value = excluded.value;

-- name: ListCollections :many
SELECT collection.id, collection.name, count(client.id) AS client_count
FROM collection
LEFT JOIN client ON client.collection_id = collection.id
  AND client.deleted = 0 AND client.is_folder = 0
GROUP BY collection.id, collection.name
ORDER BY collection.id;

-- name: AddCollection :exec
INSERT INTO collection(name) VALUES (?);

-- name: RenameCollection :exec
UPDATE collection SET name = sqlc.arg(name) WHERE id = sqlc.arg(id);

-- name: AddSourceCollection :exec
INSERT INTO collection(name, source_id) VALUES (?, ?)
ON CONFLICT(source_id) DO NOTHING;

-- name: FindSourceCollection :one
SELECT id FROM collection WHERE source_id = ?;

-- name: ListClients :many
SELECT * FROM client WHERE collection_id = ? AND deleted = 0;

-- name: GetClient :one
SELECT * FROM client WHERE id = ? AND deleted = 0;

-- name: CountPending :one
SELECT count(*) AS pending FROM source_version WHERE client_id = ? AND state = 'pending';

-- name: AddClient :exec
INSERT INTO client(collection_id, parent_id, is_folder, name, sex, comment, time_status,
  settings, tzdb_version, engine_version, source_db, source_record, user_edited)
VALUES (?, ?, ?, ?, ?, ?, 'missing', ?, ?, ?, ?, ?, ?);

-- name: UpdateText :exec
UPDATE client SET is_folder = 0, user_edited = 1,
  name = sqlc.arg(name), sex = sqlc.arg(sex), comment = sqlc.arg(comment),
  settings = sqlc.arg(settings), engine_version = sqlc.arg(engine_version)
WHERE id = sqlc.arg(id);

-- name: SetMoment :exec
UPDATE client SET local_time = sqlc.arg(local_time), zone = sqlc.arg(zone),
  offset_seconds = sqlc.arg(offset_seconds), jd_ut = sqlc.arg(jd_ut),
  time_status = sqlc.arg(time_status), place = sqlc.arg(place),
  latitude = sqlc.arg(latitude), longitude = sqlc.arg(longitude),
  tzdb_version = sqlc.arg(tzdb_version)
WHERE id = sqlc.arg(id);

-- name: GetTimeStatus :one
SELECT time_status FROM client WHERE id = ?;

-- name: SetTimeStatus :exec
UPDATE client SET time_status = sqlc.arg(time_status) WHERE id = sqlc.arg(id);

-- name: MarkEdited :exec
UPDATE client SET user_edited = 1 WHERE id = ?;

-- name: RenameClient :exec
UPDATE client SET name = sqlc.arg(name), user_edited = 1
WHERE id = sqlc.arg(id) AND deleted = 0;

-- name: SetSourceText :exec
UPDATE client SET name = sqlc.arg(name), comment = sqlc.arg(comment), deleted = 0
WHERE id = sqlc.arg(id);

-- name: SetParent :exec
UPDATE client SET parent_id = sqlc.arg(parent_id) WHERE id = sqlc.arg(id);

-- name: MoveChildren :exec
UPDATE client SET parent_id = sqlc.arg(new_parent) WHERE parent_id = sqlc.arg(old_parent);

-- name: HideImported :exec
UPDATE client SET deleted = 1 WHERE id = ? AND source_db IS NOT NULL;

-- name: DeleteOwn :exec
DELETE FROM client WHERE id = ? AND source_db IS NULL;

-- name: SetEphemeris :exec
UPDATE client SET ephemeris_version = sqlc.arg(ephemeris_version),
  engine_version = sqlc.arg(engine_version)
WHERE id = sqlc.arg(id);

-- name: FindImported :one
SELECT id, deleted FROM client WHERE source_db = ? AND source_record = ?;

-- name: ListVersions :many
SELECT * FROM source_version WHERE client_id = ? ORDER BY state <> 'accepted', id;

-- name: GetVersion :one
SELECT * FROM source_version WHERE id = ?;

-- name: AddVersion :exec
INSERT INTO source_version(client_id, file, state, time_confirmed, name, sex, comment, place,
  jd, gmt, latitude, longitude, parent)
VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?);

-- name: SetVersionState :exec
UPDATE source_version SET state = sqlc.arg(state) WHERE id = sqlc.arg(id);

-- name: RejectVersions :exec
UPDATE source_version SET state = 'rejected' WHERE client_id = ?;

-- name: ListRecentPlaces :many
SELECT place, latitude, longitude FROM client
WHERE deleted = 0 AND user_edited = 1 AND latitude IS NOT NULL AND longitude IS NOT NULL
ORDER BY id DESC;
