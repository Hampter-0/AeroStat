-- Invites: an admin invites someone by email, they pick a username and
-- password with a one-time link and get the roles and permissions set here.
CREATE TABLE invites (
    id BIGSERIAL PRIMARY KEY,
    email TEXT NOT NULL,
    token_hash TEXT NOT NULL UNIQUE,
    role_ids BIGINT[] NOT NULL DEFAULT '{}',
    permissions TEXT[] NOT NULL DEFAULT '{}',
    super_user BOOLEAN NOT NULL DEFAULT false,
    two_factor_required BOOLEAN NOT NULL DEFAULT false,
    invited_by BIGINT REFERENCES users(id) ON DELETE SET NULL,
    invited_by_name TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at TIMESTAMPTZ NOT NULL
);
CREATE UNIQUE INDEX idx_invites_email ON invites (lower(email));
