-- Notify for the whole group, like a group monitor in Uptime Kuma: one
-- message when the group goes down, none while it stays down, one when
-- everything is back up. resend_minutes repeats the down message while it
-- lasts; empty means never.
ALTER TABLE groups
    ADD COLUMN notify_together BOOLEAN NOT NULL DEFAULT false,
    ADD COLUMN resend_minutes INT,
    ADD COLUMN down_since TIMESTAMPTZ,
    ADD COLUMN last_notified_at TIMESTAMPTZ;
