-- Options per service: how an HTTP check asks, how long any check waits,
-- when a service counts as down, and pausing.
ALTER TABLE services
    ADD COLUMN http_method TEXT NOT NULL DEFAULT 'GET'
        CHECK (http_method IN ('GET', 'HEAD', 'POST', 'PUT', 'PATCH', 'DELETE', 'OPTIONS')),
    ADD COLUMN http_headers TEXT,
    ADD COLUMN http_body TEXT,
    ADD COLUMN auth_type TEXT NOT NULL DEFAULT 'none'
        CHECK (auth_type IN ('none', 'basic', 'bearer')),
    ADD COLUMN auth_username TEXT,
    -- Encrypted with SECRET_KEY, never sent back to the panel.
    ADD COLUMN auth_secret TEXT,
    ADD COLUMN ignore_tls BOOLEAN NOT NULL DEFAULT false,
    ADD COLUMN timeout_seconds INTEGER NOT NULL DEFAULT 10
        CHECK (timeout_seconds BETWEEN 1 AND 60),
    ADD COLUMN max_redirects INTEGER NOT NULL DEFAULT 10
        CHECK (max_redirects BETWEEN 0 AND 20),
    ADD COLUMN upside_down BOOLEAN NOT NULL DEFAULT false,
    -- Empty means the setting under Settings, Monitoring.
    ADD COLUMN down_after_checks INTEGER
        CHECK (down_after_checks BETWEEN 1 AND 10),
    ADD COLUMN retry_interval_seconds INTEGER
        CHECK (retry_interval_seconds BETWEEN 20 AND 86400),
    ADD COLUMN paused_at TIMESTAMPTZ;

-- Heartbeat checks wait for a call from the service itself, WebSocket checks
-- do the opening handshake.
ALTER TABLE services DROP CONSTRAINT services_check_type;
ALTER TABLE services ADD CONSTRAINT services_check_type CHECK (check_type IN (
    'http', 'tcp', 'dns', 'ping', 'docker', 'postgres', 'mysql', 'redis',
    'minecraft', 'bedrock', 'source', 'smtp', 'imap', 'pop3', 'push', 'websocket'
));

ALTER TABLE services
    -- The secret part of the push URL of a heartbeat check.
    ADD COLUMN push_token TEXT UNIQUE,
    ADD COLUMN last_push_at TIMESTAMPTZ,
    -- When waiting for heartbeats started, so a new or resumed check gets a
    -- full interval before it counts as down.
    ADD COLUMN push_started_at TIMESTAMPTZ,
    -- A value in a JSON answer that must match, like status = ok.
    ADD COLUMN json_path TEXT,
    ADD COLUMN json_expected TEXT,
    ADD COLUMN http_proxy TEXT,
    -- A client certificate for mTLS, in PEM. The key is encrypted with
    -- SECRET_KEY and never sent back to the panel.
    ADD COLUMN client_cert TEXT,
    ADD COLUMN client_key TEXT;
