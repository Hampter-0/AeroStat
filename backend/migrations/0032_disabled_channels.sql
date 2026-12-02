-- Channels turned off with the switch keep their URL, so they can be turned on again.
ALTER TABLE notification_settings ADD COLUMN disabled_channels text[] NOT NULL DEFAULT '{}';
