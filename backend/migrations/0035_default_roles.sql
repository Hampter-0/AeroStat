-- Ready-made roles for common jobs. A role with the same handle that
-- already exists stays as it is.
INSERT INTO roles (name, handle, permissions) VALUES
    ('Viewer', 'viewer', ARRAY['incidents.view', 'maintenance.view', 'services.view']),
    ('Editor', 'editor', ARRAY['incidents.create', 'incidents.edit', 'incidents.update', 'incidents.view', 'maintenance.cancel', 'maintenance.create', 'maintenance.edit', 'maintenance.update', 'maintenance.view', 'services.view']),
    ('Incident manager', 'incident-manager', ARRAY['incidents.create', 'incidents.delete', 'incidents.edit', 'incidents.update', 'incidents.view', 'services.view']),
    ('Maintenance planner', 'maintenance-planner', ARRAY['maintenance.cancel', 'maintenance.create', 'maintenance.delete', 'maintenance.edit', 'maintenance.update', 'maintenance.view', 'services.view']),
    ('On call', 'on-call', ARRAY['incidents.create', 'incidents.update', 'incidents.view', 'maintenance.view', 'services.check', 'services.view']),
    ('Service manager', 'service-manager', ARRAY['groups.create', 'groups.delete', 'groups.edit', 'services.check', 'services.create', 'services.delete', 'services.edit', 'services.view']),
    ('Support', 'support', ARRAY['activity.view', 'incidents.create', 'incidents.update', 'incidents.view', 'maintenance.view', 'services.view']),
    ('Designer', 'designer', ARRAY['services.view', 'settings.appearance']),
    ('System manager', 'system-manager', ARRAY['activity.view', 'settings.docker', 'settings.general', 'settings.monitoring', 'settings.notifications', 'settings.time', 'system.backups', 'system.deliveries', 'system.deliveries_retry', 'system.email', 'system.view']),
    ('User manager', 'user-manager', ARRAY['activity.view', 'roles.view', 'users.create', 'users.delete', 'users.edit', 'users.view']),
    ('Auditor', 'auditor', ARRAY['activity.view', 'incidents.view', 'maintenance.view', 'roles.view', 'services.view', 'system.deliveries', 'system.view', 'users.view'])
ON CONFLICT (handle) DO NOTHING;

-- Owners and admins get the email about a new version, like the update
-- notice in the panel. They can turn it off on their Profile.
UPDATE users SET email_events = array_append(email_events, 'admin_update_available')
WHERE email IS NOT NULL AND user_is_super(id) AND NOT ('admin_update_available' = ANY(email_events));
