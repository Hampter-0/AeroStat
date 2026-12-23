-- The product is called AeroStatus now. Setup saved the old product name as
-- the site name when nobody typed another one.
UPDATE settings SET value = 'AeroStatus', updated_at = now() WHERE key = 'site_name' AND value = 'AeroStat';
