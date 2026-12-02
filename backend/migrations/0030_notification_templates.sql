-- Own wording per notification: {"service_down": {"title": "...", "body": "..."}}.
ALTER TABLE notification_settings ADD COLUMN templates jsonb NOT NULL DEFAULT '{}'::jsonb;
