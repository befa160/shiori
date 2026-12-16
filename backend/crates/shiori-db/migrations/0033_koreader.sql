-- Position de lecture avec KOReader (1.6b). KOReader ne désigne un fichier que par son empreinte
-- (MD5 de quelques extraits) : elle est notée quand le tome est téléchargé par le catalogue OPDS.
CREATE TABLE koreader_documents (
  fingerprint TEXT PRIMARY KEY,          -- 32 caractères hexadécimaux
  volume_id   TEXT NOT NULL REFERENCES volumes(id) ON DELETE CASCADE
);
CREATE INDEX koreader_documents_volume ON koreader_documents(volume_id);

-- Appareil qui a envoyé la position en cours : KOReader ne se repropose pas la sienne.
CREATE TABLE koreader_devices (
  user_id   INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  volume_id TEXT NOT NULL REFERENCES volumes(id) ON DELETE CASCADE,
  device    TEXT NOT NULL,
  device_id TEXT NOT NULL,
  saved_at  TEXT NOT NULL,               -- = reading_progress.updated_at tant qu'elle est la dernière
  PRIMARY KEY (user_id, volume_id)
);
CREATE INDEX koreader_devices_volume ON koreader_devices(volume_id);
