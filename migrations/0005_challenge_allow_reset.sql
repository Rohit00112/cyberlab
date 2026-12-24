ALTER TABLE challenges
    ADD COLUMN IF NOT EXISTS allow_reset boolean NOT NULL DEFAULT false;
