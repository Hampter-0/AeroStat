-- Notifications in the panel are gone: messages go to Discord, Slack,
-- webhooks and email, and the panel shows short toasts after an action.
DROP TABLE IF EXISTS panel_notifications;
ALTER TABLE users
    DROP COLUMN IF EXISTS panel_events,
    DROP COLUMN IF EXISTS panel_muted_until,
    DROP COLUMN IF EXISTS panel_enabled;
