-- Your own code as separate themes that can be turned on and off, for the
-- status page, the panel or both. Replaces the four custom code settings.
CREATE TABLE code_themes (
    id bigserial PRIMARY KEY,
    name text NOT NULL,
    target text NOT NULL DEFAULT 'status' CHECK (target IN ('status', 'panel', 'both')),
    enabled boolean NOT NULL DEFAULT false,
    css text NOT NULL DEFAULT '',
    header_html text NOT NULL DEFAULT '',
    footer_html text NOT NULL DEFAULT '',
    js text NOT NULL DEFAULT '',
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now()
);

INSERT INTO code_themes (name, target, enabled, css, header_html, footer_html, js)
SELECT 'Custom code', 'status', true,
    coalesce((SELECT value FROM settings WHERE key = 'custom_css'), ''),
    coalesce((SELECT value FROM settings WHERE key = 'custom_header'), ''),
    coalesce((SELECT value FROM settings WHERE key = 'custom_footer'), ''),
    coalesce((SELECT value FROM settings WHERE key = 'custom_js'), '')
WHERE EXISTS (
    SELECT 1 FROM settings
    WHERE key IN ('custom_css', 'custom_header', 'custom_footer', 'custom_js') AND value <> ''
);

DELETE FROM settings WHERE key IN ('custom_css', 'custom_header', 'custom_footer', 'custom_js');
