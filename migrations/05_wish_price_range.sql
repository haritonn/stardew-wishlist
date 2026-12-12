ALTER TABLE wishes ADD COLUMN price_max_kopecks INTEGER CHECK (
  price_max_kopecks IS NULL OR (
    typeof(price_max_kopecks) = 'integer'
    AND price_kopecks IS NOT NULL
    AND price_max_kopecks >= price_kopecks
  )
);
