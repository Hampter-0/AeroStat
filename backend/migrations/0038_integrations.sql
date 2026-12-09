-- Telegram, Microsoft Teams, ntfy, Gotify, Pushover, Matrix and Signal. One
-- row per kind. settings holds the plain fields, secrets the tokens as one
-- sealed JSON object. Turning a channel off uses
-- notification_settings.disabled_channels, like Discord and Slack.
CREATE TABLE notification_channels (
    kind TEXT PRIMARY KEY,
    settings JSONB NOT NULL DEFAULT '{}',
    secrets TEXT,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- notify_channels: which channels a service sends to, NULL is all of them.
-- resend_minutes repeats the down message while the service stays down, and
-- down_notified_at is when the last one went out.
ALTER TABLE services
    ADD COLUMN notify_channels TEXT[],
    ADD COLUMN resend_minutes INT,
    ADD COLUMN down_notified_at TIMESTAMPTZ;
