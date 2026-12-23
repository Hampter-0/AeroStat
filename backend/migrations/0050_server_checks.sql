-- Server checks: CPU, memory, disk space, network, disk health and GPUs, read
-- from the exporters on a server.
ALTER TABLE services DROP CONSTRAINT services_check_type;
ALTER TABLE services ADD CONSTRAINT services_check_type CHECK (check_type IN (
    'http', 'tcp', 'dns', 'ping', 'docker', 'postgres', 'mysql', 'redis',
    'minecraft', 'bedrock', 'source', 'smtp', 'imap', 'pop3', 'push', 'websocket',
    'alert', 'browser', 'snmp', 'radius', 'steam', 'mqtt', 'kafka', 'grpc',
    'sqlserver', 'mongodb', 'server'
));

ALTER TABLE services
    -- Percentages from which a warning is sent. NULL means no warning.
    ADD COLUMN cpu_limit INTEGER,
    ADD COLUMN memory_limit INTEGER,
    ADD COLUMN disk_limit INTEGER,
    -- Degrees Celsius, for drives and GPUs.
    ADD COLUMN temperature_limit INTEGER,
    -- More exporter addresses on the same server, one per line.
    ADD COLUMN extra_exporters TEXT;

-- The last reading of a server. Counters only say something next to the
-- previous reading, so those are kept here too.
CREATE TABLE server_state (
    service_id TEXT PRIMARY KEY REFERENCES services (id) ON DELETE CASCADE ON UPDATE CASCADE,
    read_at TIMESTAMPTZ,
    counters JSONB,
    figures JSONB,
    -- Readings in a row above or below a limit, per figure.
    streaks JSONB NOT NULL DEFAULT '{}'
);

-- Readings are added up per 5 minutes (kept for days) and per hour (kept for
-- a year), so the table stays small however often a server is checked.
CREATE TABLE server_metrics (
    service_id TEXT NOT NULL REFERENCES services (id) ON DELETE CASCADE ON UPDATE CASCADE,
    minutes SMALLINT NOT NULL,
    metric TEXT NOT NULL,
    -- The disk, drive or GPU. Empty for figures of the whole server.
    target TEXT NOT NULL,
    bucket TIMESTAMPTZ NOT NULL,
    total DOUBLE PRECISION NOT NULL,
    samples INTEGER NOT NULL,
    highest DOUBLE PRECISION NOT NULL,
    PRIMARY KEY (service_id, minutes, bucket, metric, target)
);
CREATE INDEX server_metrics_age ON server_metrics (minutes, bucket);

CREATE TABLE server_warnings (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    service_id TEXT NOT NULL REFERENCES services (id) ON DELETE CASCADE ON UPDATE CASCADE,
    metric TEXT NOT NULL,
    target TEXT NOT NULL,
    message TEXT NOT NULL,
    -- The worst value while it lasted.
    value DOUBLE PRECISION NOT NULL,
    started_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    ended_at TIMESTAMPTZ
);
CREATE UNIQUE INDEX server_warnings_open ON server_warnings (service_id, metric, target) WHERE ended_at IS NULL;
CREATE INDEX server_warnings_service_time ON server_warnings (service_id, started_at);

UPDATE notification_settings
SET events = array_append(events, 'service_limits')
WHERE 'service_down' = ANY(events) AND NOT 'service_limits' = ANY(events);

UPDATE users
SET email_events = array_append(email_events, 'service_limits')
WHERE 'service_down' = ANY(email_events) AND NOT 'service_limits' = ANY(email_events);
