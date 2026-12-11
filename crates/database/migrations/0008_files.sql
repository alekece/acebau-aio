-- Files kept on disk, such as the 3MF models of printed pieces, with the name they were received with. A file's
-- content lies in the files directory under its identifier and revision; replacing the content moves to the next
-- revision, so the previous content stays whole until the replacement is saved. The size is in bytes.
CREATE TABLE files (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    name text NOT NULL CHECK (name <> '' AND name NOT IN ('.', '..') AND name !~ '[/\\[:cntrl:]]'),
    size numeric NOT NULL CHECK (size >= 0),
    added_at timestamptz NOT NULL DEFAULT now(),
    revision bigint NOT NULL DEFAULT 1 CHECK (revision >= 1)
);
