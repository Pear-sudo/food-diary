-- Demo accounts end at this time and are then deleted with everything in them. NULL for all others.
ALTER TABLE users ADD COLUMN expires_at INTEGER;
