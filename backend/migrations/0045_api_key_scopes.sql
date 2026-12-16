-- API keys get scopes: what a key may read. Keys made before this read
-- /metrics, like they always did.
ALTER TABLE api_keys ADD COLUMN scopes TEXT[] NOT NULL DEFAULT ARRAY['metrics'];
