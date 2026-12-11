-- Printed pieces, each known by a unique reference such as ONDRA-SOCLE-M, and the versions of their 3MF model. A
-- version is numbered after its piece's last one and keeps its own file, which no other version shares. A piece has
-- no current version until it has a version, then one of its own; the check waits for the end of the transaction, so
-- a piece and its first version can be created together. Deleting a piece deletes its versions.
CREATE TABLE printed_pieces (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    reference text NOT NULL UNIQUE,
    description text,
    current_version integer
);

CREATE TABLE printed_piece_versions (
    piece_id bigint NOT NULL REFERENCES printed_pieces ON DELETE CASCADE,
    number integer NOT NULL CHECK (number > 0),
    file_id bigint NOT NULL UNIQUE REFERENCES files,
    PRIMARY KEY (piece_id, number)
);

ALTER TABLE printed_pieces
    ADD CONSTRAINT printed_pieces_current_version_fkey FOREIGN KEY (id, current_version)
    REFERENCES printed_piece_versions (piece_id, number) DEFERRABLE INITIALLY DEFERRED;
