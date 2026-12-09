-- Keys for /metrics. Only the SHA-256 of a key is kept, the key itself is
-- shown once when it is made. prefix is the start of the key, so people can
-- tell keys apart in the panel.
CREATE TABLE api_keys (
    id BIGSERIAL PRIMARY KEY,
    name TEXT NOT NULL,
    prefix TEXT NOT NULL,
    key_hash TEXT NOT NULL UNIQUE,
    expires_at TIMESTAMPTZ,
    last_used_at TIMESTAMPTZ,
    created_by BIGINT REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

UPDATE roles SET permissions = permissions || ARRAY['system.api_keys']
WHERE 'system.backups' = ANY(permissions) AND NOT 'system.api_keys' = ANY(permissions);
UPDATE users SET permissions = permissions || ARRAY['system.api_keys']
WHERE 'system.backups' = ANY(permissions) AND NOT 'system.api_keys' = ANY(permissions);
