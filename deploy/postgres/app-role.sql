-- The account of the API and the worker. Runs as the owner of the database after every migration,
-- in one transaction, and can run again at any time.
\set ON_ERROR_STOP on
\getenv app_password APP_DB_PASSWORD
\if :{?app_password}
\else
  \echo 'APP_DB_PASSWORD is required'
  \quit 1
\endif

SELECT 'CREATE ROLE cyberlab_app' WHERE NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'cyberlab_app') \gexec
ALTER ROLE cyberlab_app WITH LOGIN NOINHERIT NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION NOBYPASSRLS
  PASSWORD :'app_password';

REVOKE CREATE ON SCHEMA public FROM PUBLIC;
GRANT CONNECT ON DATABASE cyberlab TO cyberlab_app;
GRANT USAGE ON SCHEMA public TO cyberlab_app;
REVOKE ALL ON ALL TABLES IN SCHEMA public FROM cyberlab_app;
GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA public TO cyberlab_app;
-- The audit log only grows, and the list of migrations belongs to the owner.
REVOKE UPDATE, DELETE ON audit_logs FROM cyberlab_app;
REVOKE INSERT, UPDATE, DELETE ON schema_migrations FROM cyberlab_app;
DO $$
BEGIN
  IF to_regclass('alembic_version') IS NOT NULL THEN
    REVOKE ALL ON alembic_version FROM cyberlab_app;
  END IF;
END $$;

-- The two accounts of the former helper service own nothing. They are removed with their rights.
DO $$
DECLARE old text;
BEGIN
  FOR old IN SELECT rolname FROM pg_roles WHERE rolname IN ('cyberlab_security_core', 'cyberlab_security_writer') LOOP
    EXECUTE format('REVOKE ALL ON ALL TABLES IN SCHEMA public FROM %I', old);
    EXECUTE format('DROP OWNED BY %I', old);
    EXECUTE format('DROP ROLE %I', old);
  END LOOP;
END $$;
