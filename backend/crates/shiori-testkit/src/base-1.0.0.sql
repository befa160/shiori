-- Base d'une instance en 1.0.0 (schéma 0001 à 0022), au moins une ligne par table, telle que la
-- 1.0.0 l'écrivait. Ne jamais la remettre au schéma actuel : elle sert à tester la montée.
INSERT INTO libraries (id, name, root, created_at, kind, watch, deep_checked_at) VALUES
  (1, 'Mangas', '/bib/mangas', '2026-11-22T10:00:00.000Z', 'manga', 1, '2026-11-22T11:00:00.000Z');
INSERT INTO series (id, library_id, folder, name, publication_status, created_at) VALUES
  (1, 1, 'Été à Nagasaki', 'Été à Nagasaki', 'ongoing', '2026-11-22T10:05:00.000Z');
INSERT INTO volumes (id, size, format, status, page_count, scanner_version, scanned_at) VALUES
  ('1111111111111111111111111111111111111111111111111111111111111111', 3000, 'cbz', 'ok', 3, 1, '2026-11-22T10:05:00.000Z');
INSERT INTO pages (id, volume_id, ordinal, entry_name, entry_name_raw, archive_index, media_type, width, height, compressed_size, size, crc32, status) VALUES
  ('aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa1', '1111111111111111111111111111111111111111111111111111111111111111', 0, '001.jpg', X'3030312E6A7067', 0, 'image/jpeg', 800, 1200, 1000, 1000, 1, 'ok'),
  ('aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa2', '1111111111111111111111111111111111111111111111111111111111111111', 1, '002.jpg', X'3030322E6A7067', 1, 'image/jpeg', 800, 1200, 1000, 1000, 2, 'ok'),
  ('aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa3', '1111111111111111111111111111111111111111111111111111111111111111', 2, '003.jpg', X'3030332E6A7067', 2, 'image/jpeg', 800, 1200, 1000, 1000, 3, 'ok');
INSERT INTO scan_runs (id, root, options, started_at, finished_at, library_id, origin, status, files_total, files_ok) VALUES
  (1, '/bib/mangas', '{}', '2026-11-22T10:04:00.000Z', '2026-11-22T10:05:00.000Z', 1, 'api', 'completed', 1, 1);
INSERT INTO file_locations (path, volume_id, size, mtime_ns, last_seen_at, library_id, series_id, kind, number, number_end, last_seen_run) VALUES
  ('/bib/mangas/Été à Nagasaki/Tome 01.cbz', '1111111111111111111111111111111111111111111111111111111111111111', 3000, 1795000000000000000, '2026-11-22T10:05:00.000Z', 1, 1, 'volume', 1, NULL, 1);
INSERT INTO scan_issues (id, scan_run_id, volume_id, path, severity, code, entry_name, message) VALUES
  (1, 1, '1111111111111111111111111111111111111111111111111111111111111111', '/bib/mangas/Été à Nagasaki/Tome 01.cbz', 'info', 'unexpected_entry', 'Thumbs.db', 'entrée ignorée');
INSERT INTO scan_run_logs (id, scan_run_id, at, level, path, code, message) VALUES
  (1, 1, '2026-11-22T10:05:00.000Z', 'info', NULL, NULL, 'passe terminée');
INSERT INTO legacy_progress (volume_id, page_id, ordinal, finished_at, updated_at) VALUES
  ('1111111111111111111111111111111111111111111111111111111111111111', 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa2', 1, NULL, '2026-11-17T09:00:00.000Z');
INSERT INTO legacy_series_settings (series_id, reading_mode, page_layout, page_turn) VALUES (1, 'rtl', NULL, NULL);
-- La ligne unique des réglages est créée par les migrations.
UPDATE app_settings SET language = 'fr', metadata_online = 1,
  metadata_sources = '["wikipedia","anilist","mangadex"]', theme = 'dark', full_scan_hours = 6;
INSERT INTO series_metadata (series_id, edited, merged, merged_en) VALUES
  (1, '{"summary":"Résumé écrit à la main."}', '{}', '{}');
INSERT INTO volume_edits (volume_id, edited) VALUES
  ('1111111111111111111111111111111111111111111111111111111111111111', '{"title":"Le départ"}');
INSERT INTO volume_metadata (volume_id, source, data) VALUES
  ('1111111111111111111111111111111111111111111111111111111111111111', 'comicinfo', '{"series":"Été à Nagasaki","number":"1"}');
INSERT INTO covers (id, media_type, width, height, data, created_at) VALUES
  ('cover-1', 'image/jpeg', 2, 3, X'FFD8FFD9', '2026-11-22T10:06:00.000Z');
-- Fiche liée (genres et auteurs relus au démarrage), recherche sans résultat (supprimée par
-- 0032 pour être refaite), erreur réseau notée (gardée).
INSERT INTO series_sources (series_id, source, external_id, matched_by, data, candidates, checked_at, last_error, unlinked) VALUES
  (1, 'anilist', '30001', 'auto', '{"id":"30001","titles":[{"lang":"ja","text":"Natsu"}],"summaries":[{"lang":"en","text":"Summer."}],"authors":[{"name":"Aoi Mori","story":true,"art":true}],"genres":["Drama","Romance"],"tags":["Seinen"],"year":2019,"status":"ongoing","links":["https://anilist.co/manga/30001"],"cover_url":null}', NULL, '2026-11-22T10:06:00.000Z', NULL, 0),
  (1, 'mangadex', NULL, NULL, NULL, '[]', '2026-11-22T10:06:00.000Z', NULL, 0),
  (1, 'wikipedia', NULL, NULL, NULL, NULL, '2026-11-22T10:06:00.000Z', 'offline', 0);
INSERT INTO users (id, username, username_key, password_hash, role, must_change_password, disabled_at, created_at, password_changed_at) VALUES
  (1, 'Élodie', 'élodie', '$argon2id$v=19$m=19456,t=2,p=1$c2VsZGVzZWw$aGFjaGFnZWR1bW90ZGVwYXNzZQ', 'admin', 0, NULL, '2026-11-22T09:00:00.000Z', '2026-11-22T09:00:00.000Z'),
  (2, 'bruno', 'bruno', '$argon2id$v=19$m=19456,t=2,p=1$c2VsZGVzZWw$aGFjaGFnZWR1bW90ZGVwYXNzZQ', 'reader', 1, NULL, '2026-11-22T09:10:00.000Z', '2026-11-22T09:10:00.000Z');
INSERT INTO user_libraries (user_id, library_id) VALUES (2, 1);
INSERT INTO sessions (id, token_hash, user_id, label, created_at, last_seen_at, expires_at) VALUES
  (1, 'bbbb', 1, 'Firefox sur Linux', '2026-11-22T09:00:00.000Z', '2026-11-22T12:00:00.000Z', '2027-02-20T12:00:00.000Z');
-- Tome fini par l'administratrice : 0023 en tire une journée de lecture.
INSERT INTO reading_progress (user_id, volume_id, page_id, ordinal, finished_at, updated_at) VALUES
  (1, '1111111111111111111111111111111111111111111111111111111111111111', 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa3', 2, '2026-11-21T20:00:00.000Z', '2026-11-21T20:00:00.000Z'),
  (2, '1111111111111111111111111111111111111111111111111111111111111111', 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa2', 1, NULL, '2026-11-22T08:00:00.000Z');
INSERT INTO user_series_settings (user_id, series_id, reading_mode, page_layout, page_turn) VALUES (2, 1, 'vertical', 'single', NULL);
INSERT INTO user_settings (user_id, language, theme, page_turn) VALUES (2, 'en', 'oled', 'ltr');
INSERT INTO user_totp (user_id, secret, enabled_at, last_step) VALUES (1, 'JBSWY3DPEHPK3PXP', '2026-11-22T09:05:00.000Z', 0);
INSERT INTO user_recovery_codes (user_id, code_hash, used_at) VALUES (1, 'cccc', NULL);
INSERT INTO api_tokens (id, user_id, name, token_hash, prefix, created_at, last_used_at, expires_at) VALUES
  (1, 1, 'Liseuse', 'dddd', 'abcd1234', '2026-11-22T09:20:00.000Z', NULL, NULL);
