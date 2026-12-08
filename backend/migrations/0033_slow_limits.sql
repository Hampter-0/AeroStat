
UPDATE services s
SET slow_above_ms = LEAST(60000, CEIL(GREATEST(m.median * 2, m.median + 100) / 10.0) * 10)::int
FROM (
    SELECT service_id, percentile_cont(0.5) WITHIN GROUP (ORDER BY response_time) AS median
    FROM metrics
    WHERE status = 'online' AND checked_at >= now() - interval '7 days'
    GROUP BY service_id
) m
WHERE s.id = m.service_id
  AND s.slow_above_ms IS NULL
  AND s.slow_alerts
  AND NOT EXISTS (SELECT 1 FROM settings WHERE key = 'slow_alert_percent' AND value = 'off');

-- A service with its warning turned off has no limit now.
UPDATE services SET slow_above_ms = NULL WHERE NOT slow_alerts;

UPDATE services SET slow_since = NULL, slow_ms = NULL, slow_usual_ms = NULL
WHERE slow_since IS NOT NULL AND slow_above_ms IS NULL;
UPDATE slow_periods SET ended_at = now()
WHERE ended_at IS NULL AND service_id IN (SELECT id FROM services WHERE slow_above_ms IS NULL);

ALTER TABLE services DROP COLUMN slow_alerts;
ALTER TABLE services RENAME COLUMN slow_usual_ms TO slow_limit_ms;
DELETE FROM settings WHERE key = 'slow_alert_percent';
