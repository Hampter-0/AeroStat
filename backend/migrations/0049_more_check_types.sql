-- More servers to check: message brokers, more databases, network devices,
-- gRPC services and pages opened in a real browser.
ALTER TABLE services DROP CONSTRAINT services_check_type;
ALTER TABLE services ADD CONSTRAINT services_check_type CHECK (check_type IN (
    'http', 'tcp', 'dns', 'ping', 'docker', 'postgres', 'mysql', 'redis',
    'minecraft', 'bedrock', 'source', 'smtp', 'imap', 'pop3', 'push', 'websocket',
    'alert', 'browser', 'snmp', 'radius', 'steam', 'mqtt', 'kafka', 'grpc',
    'sqlserver', 'mongodb'
));

ALTER TABLE services
    -- For protocols that have no port of their own for TLS.
    ADD COLUMN use_tls BOOLEAN NOT NULL DEFAULT false,
    -- What to ask for: an SNMP OID, an MQTT topic or a gRPC service name.
    ADD COLUMN probe_query TEXT;
