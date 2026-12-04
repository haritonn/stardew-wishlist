CREATE TABLE profiles (
  user_id INTEGER PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
  display_name TEXT NOT NULL CHECK (length(trim(display_name)) BETWEEN 1 AND 40),
  note TEXT CHECK (length(note) <= 120),
  favorite_skill TEXT CHECK (favorite_skill IN ('farming', 'fishing', 'foraging', 'mining', 'combat'))
);
