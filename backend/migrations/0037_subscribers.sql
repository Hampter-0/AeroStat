-- People who get incident and maintenance updates by email. They sign up on
-- the status page and confirm with a link first.
CREATE TABLE subscribers (
    id BIGSERIAL PRIMARY KEY,
    email TEXT NOT NULL UNIQUE,
    -- For the unsubscribe link in every email.
    token TEXT NOT NULL UNIQUE,
    -- NULL means everything. Otherwise group ids, and 'other' for services
    -- without a group.
    group_ids TEXT[],
    confirmed_at TIMESTAMPTZ,
    -- A sign-up or a change that waits for its confirm link. Only the hash
    -- of the link's token is kept.
    pending_hash TEXT UNIQUE,
    pending_group_ids TEXT[],
    pending_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

UPDATE roles SET permissions = permissions || ARRAY['subscribers.view', 'subscribers.edit', 'subscribers.delete']
WHERE 'settings.notifications' = ANY(permissions) AND NOT 'subscribers.view' = ANY(permissions);
UPDATE users SET permissions = permissions || ARRAY['subscribers.view', 'subscribers.edit', 'subscribers.delete']
WHERE 'settings.notifications' = ANY(permissions) AND NOT 'subscribers.view' = ANY(permissions);
