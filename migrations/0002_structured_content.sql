-- Add structured interactive Learning Studio JSON payload to documents
ALTER TABLE documents
    ADD COLUMN IF NOT EXISTS structured_json JSONB NOT NULL DEFAULT '{}'::jsonb;
