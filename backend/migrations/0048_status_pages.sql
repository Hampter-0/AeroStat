-- Extra status pages. The main page is not in this table: it keeps its
-- settings in `settings` and its services through services.show_on_page.
CREATE TABLE status_pages (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    name TEXT NOT NULL,
    -- The page is at /s/<slug> on the main address.
    slug TEXT NOT NULL UNIQUE,
    -- Its own hostname, without scheme or port.
    domain TEXT UNIQUE,
    description TEXT,
    contact_url TEXT,
    -- NULL follows the main page.
    theme TEXT,
    primary_color TEXT,
    -- Comma separated, like the setting with the same name.
    hidden_notices TEXT NOT NULL DEFAULT '',
    subscribe_email BOOLEAN NOT NULL DEFAULT false,
    private BOOLEAN NOT NULL DEFAULT false,
    password_hash TEXT,
    -- Signs the visitor cookie of a private page.
    page_key TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE status_page_services (
    page_id BIGINT NOT NULL REFERENCES status_pages(id) ON DELETE CASCADE,
    service_id TEXT NOT NULL REFERENCES services(id) ON DELETE CASCADE,
    PRIMARY KEY (page_id, service_id)
);
CREATE INDEX status_page_services_service ON status_page_services (service_id);

-- NULL is the main page. An address can subscribe to each page once.
ALTER TABLE subscribers ADD COLUMN page_id BIGINT REFERENCES status_pages(id) ON DELETE CASCADE;
ALTER TABLE subscribers DROP CONSTRAINT subscribers_email_key;
CREATE UNIQUE INDEX subscribers_email_page ON subscribers (email, COALESCE(page_id, 0));

-- Set when the last service of an incident or maintenance is deleted and that
-- service was not on the main page. Without services it would show there.
ALTER TABLE incidents ADD COLUMN off_main_page BOOLEAN NOT NULL DEFAULT false;
ALTER TABLE maintenance ADD COLUMN off_main_page BOOLEAN NOT NULL DEFAULT false;
