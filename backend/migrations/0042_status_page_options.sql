-- Status page options per service and group: a description, a link on the
-- name, hiding it from the status page, and whether a group starts open.
ALTER TABLE services
    ADD COLUMN description TEXT,
    ADD COLUMN public_link TEXT,
    ADD COLUMN show_on_page BOOLEAN NOT NULL DEFAULT true;
ALTER TABLE groups
    ADD COLUMN show_on_page BOOLEAN NOT NULL DEFAULT true,
    ADD COLUMN open_by_default BOOLEAN NOT NULL DEFAULT false;
-- Until now the first group with services was always open, so it stays that way.
UPDATE groups SET open_by_default = true WHERE id = (
    SELECT g.id FROM groups g
    WHERE EXISTS (SELECT 1 FROM services s WHERE s.group_id = g.id)
    ORDER BY g.sort_order, g.name LIMIT 1
);
