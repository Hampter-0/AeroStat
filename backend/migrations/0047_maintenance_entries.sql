-- Posting "in progress" or "completed" moves the window to now. These keep
-- the planned times, so the next window of a series doesn't copy the moved
-- ones. Empty while the window was never moved.
ALTER TABLE maintenance
    ADD COLUMN planned_start TIMESTAMPTZ,
    ADD COLUMN planned_end TIMESTAMPTZ;

-- The start and end of maintenance now get their own entry on the timeline.
-- Windows that already ended without one get it here.
INSERT INTO maintenance_updates (maintenance_id, status, message, created_at)
SELECT m.id, 'completed', 'Maintenance is complete.', GREATEST(m.scheduled_end, last.created_at + interval '1 millisecond')
FROM maintenance m
JOIN LATERAL (
    SELECT u.status, u.created_at
    FROM maintenance_updates u
    WHERE u.maintenance_id = m.id
    ORDER BY u.created_at DESC, u.id DESC
    LIMIT 1
) last ON true
WHERE m.status <> 'cancelled' AND m.scheduled_end <= now() AND last.status NOT IN ('completed', 'cancelled');
