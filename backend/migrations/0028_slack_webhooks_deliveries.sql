-- Slack and your own webhook next to Discord. The secret signs each webhook
-- request, so the receiver can check it came from this AeroStat.
ALTER TABLE notification_settings
    ADD COLUMN slack_webhook_url TEXT,
    ADD COLUMN webhook_url TEXT,
    ADD COLUMN webhook_secret TEXT;

-- Every message sent to Discord, Slack, a webhook or by email, with what was
-- sent, so a failed one can be sent again. Security emails (reset links,
-- codes) are never stored here. Kept for 30 days.
CREATE TABLE deliveries (
    id BIGSERIAL PRIMARY KEY,
    channel TEXT NOT NULL,
    kind TEXT NOT NULL,
    title TEXT NOT NULL,
    target TEXT NOT NULL,
    ok BOOLEAN NOT NULL,
    error TEXT,
    payload JSONB NOT NULL,
    retry_of BIGINT REFERENCES deliveries(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX deliveries_created ON deliveries (created_at DESC);

-- Whoever could change the notification settings can see the log and send
-- failed messages again.
UPDATE roles SET permissions = permissions || ARRAY['system.deliveries', 'system.deliveries_retry']
WHERE 'settings.notifications' = ANY(permissions) AND NOT 'system.deliveries' = ANY(permissions);
UPDATE users SET permissions = permissions || ARRAY['system.deliveries', 'system.deliveries_retry']
WHERE 'settings.notifications' = ANY(permissions) AND NOT 'system.deliveries' = ANY(permissions);
