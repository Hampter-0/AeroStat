-- Recurring maintenance: the newest window of a series holds the rule. When
-- it ends, the next window is made and the rule moves to it.
ALTER TABLE maintenance
    ADD COLUMN repeat_kind TEXT,
    ADD COLUMN repeat_cron TEXT,
    ADD COLUMN repeat_timezone TEXT;

-- A call link for the team while an incident is open.
ALTER TABLE incidents ADD COLUMN meeting_url TEXT;
