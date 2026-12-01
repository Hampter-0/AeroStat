-- Mail server checks: SMTP, IMAP and POP3 read the server greeting.
ALTER TABLE services DROP CONSTRAINT services_check_type;
ALTER TABLE services ADD CONSTRAINT services_check_type CHECK (check_type IN (
    'http', 'tcp', 'dns', 'ping', 'docker', 'postgres', 'mysql', 'redis',
    'minecraft', 'bedrock', 'source', 'smtp', 'imap', 'pop3'
));
