-- Rapprochement automatique par ordre de priorité des noms (version 1.4.5) : les séries restées
-- à confirmer sont recherchées une fois de plus, beaucoup se relient seules (« Beach Stars »).
-- Comic Vine n'est cherchée qu'à la demande : ses candidats restent ; un lien retiré aussi.
DELETE FROM series_sources
WHERE external_id IS NULL AND last_error IS NULL AND NOT unlinked AND source <> 'comicvine';
