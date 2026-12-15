-- Alert webhook checks: Grafana, Alertmanager or Zabbix send alerts to the
-- push URL, the service is down while one fires and is never checked itself.
ALTER TABLE services DROP CONSTRAINT services_check_type;
ALTER TABLE services ADD CONSTRAINT services_check_type CHECK (check_type IN (
    'http', 'tcp', 'dns', 'ping', 'docker', 'postgres', 'mysql', 'redis',
    'minecraft', 'bedrock', 'source', 'smtp', 'imap', 'pop3', 'push', 'websocket',
    'alert'
));

-- A session an admin opened to view the panel as someone else. It points to
-- the admin, so the panel shows who is looking and blocks security changes.
ALTER TABLE sessions ADD COLUMN impersonator_id BIGINT REFERENCES users(id) ON DELETE CASCADE;
