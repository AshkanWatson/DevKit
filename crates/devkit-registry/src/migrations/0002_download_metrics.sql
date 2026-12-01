-- P5-10: real byte metrics for download progress (ADR 0011).
-- Both columns are nullable: older events and non-download stages have no
-- byte counts, and the UI must show "unavailable" instead of guessing.
ALTER TABLE installation_events ADD COLUMN bytes_downloaded INTEGER;
ALTER TABLE installation_events ADD COLUMN size_bytes INTEGER;
