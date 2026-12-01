-- When a service was slower than usual, so the uptime bars can show it per
-- day. A period stays open (no ended_at) while the service is still slow.
CREATE TABLE slow_periods (
    id BIGSERIAL PRIMARY KEY,
    service_id TEXT NOT NULL REFERENCES services(id) ON DELETE CASCADE,
    started_at TIMESTAMPTZ NOT NULL,
    ended_at TIMESTAMPTZ
);

CREATE INDEX slow_periods_service_time ON slow_periods (service_id, started_at);

-- Services that are slow right now start with an open period.
INSERT INTO slow_periods (service_id, started_at)
SELECT id, slow_since FROM services WHERE slow_since IS NOT NULL;

-- Which services an incident or maintenance covered at the moment of each
-- update, for the info button on the timeline. Filled in by the database
-- when an update is added, so every way of adding one keeps it.
ALTER TABLE incident_updates ADD COLUMN affected_services TEXT[];
ALTER TABLE maintenance_updates ADD COLUMN affected_services TEXT[];

-- Older updates only have the current list to go by.
UPDATE incident_updates u SET affected_services = i.affected_services
FROM incidents i WHERE i.id = u.incident_id;
UPDATE maintenance_updates u SET affected_services = m.affected_services
FROM maintenance m WHERE m.id = u.maintenance_id;

CREATE FUNCTION incident_update_services() RETURNS trigger AS $$
BEGIN
    IF NEW.affected_services IS NULL THEN
        SELECT affected_services INTO NEW.affected_services FROM incidents WHERE id = NEW.incident_id;
    END IF;
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER incident_update_services BEFORE INSERT ON incident_updates
FOR EACH ROW EXECUTE FUNCTION incident_update_services();

CREATE FUNCTION maintenance_update_services() RETURNS trigger AS $$
BEGIN
    IF NEW.affected_services IS NULL THEN
        SELECT affected_services INTO NEW.affected_services FROM maintenance WHERE id = NEW.maintenance_id;
    END IF;
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER maintenance_update_services BEFORE INSERT ON maintenance_updates
FOR EACH ROW EXECUTE FUNCTION maintenance_update_services();

-- The logs page in the panel is gone; read them with `docker compose logs backend`.
UPDATE roles SET permissions = array_remove(permissions, 'system.logs') WHERE 'system.logs' = ANY(permissions);
UPDATE users SET permissions = array_remove(permissions, 'system.logs') WHERE 'system.logs' = ANY(permissions);
