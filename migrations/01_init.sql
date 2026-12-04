CREATE TABLE users (
  id INTEGER PRIMARY KEY,
  login TEXT NOT NULL UNIQUE,
  password_hash TEXT NOT NULL
);

CREATE TABLE wishes (
  id INTEGER PRIMARY KEY,
  name TEXT NOT NULL,
  category TEXT NOT NULL,
  note TEXT,
  url TEXT,
  price_kopecks INTEGER CHECK (price_kopecks >= 0),
  wish_strength DECIMAL(2, 1) CHECK (wish_strength BETWEEN 0 AND 5),
  owner_id INTEGER NOT NULL REFERENCES users(id)
)
