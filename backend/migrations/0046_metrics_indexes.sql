-- Uptime, response times and the checks after each check only need the
-- status and response time of a service's checks. With them in the index,
-- Postgres reads them from the index alone instead of every full row.
CREATE INDEX idx_metrics_service_checked_cover ON metrics (service_id, checked_at DESC) INCLUDE (status, response_time);
DROP INDEX idx_metrics_service_checked;

-- Check details are only kept for a few days. This lets the daily cleanup
-- find the rows that still have them without reading the rest.
CREATE INDEX idx_metrics_details ON metrics (checked_at) WHERE details IS NOT NULL;
