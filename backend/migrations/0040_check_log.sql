-- The check log under System lists checks of every service, newest first,
-- and can show only the failed ones.
CREATE INDEX idx_metrics_checked ON metrics (checked_at DESC);
CREATE INDEX idx_metrics_failed ON metrics (checked_at DESC) WHERE status <> 'online';
