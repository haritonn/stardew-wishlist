-- The editor saves a complete presentation alongside the profile in one write.
ALTER TABLE profiles ADD COLUMN appearance TEXT CHECK (appearance IS NULL OR json_valid(appearance));
