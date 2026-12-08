
UPDATE settings SET value = '{}', updated_at = now()
WHERE key = 'theme_colors'
  AND value ~ '^\s*\{'
  AND (value::jsonb ? 'light' OR value::jsonb ? 'dark')
  AND EXISTS (
      SELECT 1 FROM settings
      WHERE key = 'theme' AND value IN ('midnight', 'dracula', 'solarized', 'gruvbox')
  );

UPDATE settings
SET value = (value::jsonb - 'midnight' - 'dracula' - 'solarized' - 'gruvbox')::text, updated_at = now()
WHERE key = 'theme_colors'
  AND value ~ '^\s*\{'
  AND NOT (value::jsonb ? 'light' OR value::jsonb ? 'dark');

UPDATE settings SET value = 'default', updated_at = now()
WHERE key = 'theme' AND value IN ('midnight', 'dracula', 'solarized', 'gruvbox');
