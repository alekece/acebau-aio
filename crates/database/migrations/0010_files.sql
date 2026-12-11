-- Files, such as the 3MF models of printed pieces, with the name they were received with. A file's content lies in
-- the storage under its key, which a copy of the file shares; replacing the content keeps it under a new key, so the
-- previous content stays whole until the replacement is saved. The size is in bytes.
CREATE TABLE files (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    name text NOT NULL CHECK (name <> '' AND name NOT IN ('.', '..') AND name !~ '[/\\[:cntrl:]]'),
    size numeric NOT NULL CHECK (size >= 0),
    added_at timestamptz NOT NULL DEFAULT now(),
    storage_key text NOT NULL
);
