-- The application wrote these columns, but no earlier migration created them (D01 in PROJECT_SPEC.md),
-- so every lab launch failed on a migrated database.
ALTER TABLE provisioning_jobs
    ADD COLUMN IF NOT EXISTS deadline      timestamptz,
    ADD COLUMN IF NOT EXISTS error_message text,
    ADD COLUMN IF NOT EXISTS result        json,
    ADD COLUMN IF NOT EXISTS updated_at    timestamptz NOT NULL DEFAULT now();
