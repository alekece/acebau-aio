CREATE TYPE library_file_type AS ENUM ('model', 'image', 'file');

ALTER TABLE files
    ADD COLUMN file_type library_file_type NOT NULL DEFAULT 'file',
    ADD COLUMN extension text,
    ADD COLUMN content_hash bytea CHECK (octet_length(content_hash) = 32);

UPDATE files SET extension = lower(substring(name FROM '\.([^.]+)$'));

UPDATE files SET file_type = CASE
    WHEN lower(name) ~ '\.(3mf|step|stp|stl)$' THEN 'model'::library_file_type
    ELSE 'image'::library_file_type
END WHERE lower(name) ~ '\.(3mf|step|stp|stl|png|jpe?g|gif|webp|svg|bmp|tiff?|avif|heic)$';

ALTER TABLE printed_piece_versions
    DROP CONSTRAINT printed_piece_versions_file_id_fkey,
    ADD FOREIGN KEY (file_id) REFERENCES files ON DELETE SET NULL;
ALTER TABLE product_versions
    DROP CONSTRAINT product_versions_model_file_id_fkey,
    ADD FOREIGN KEY (model_file_id) REFERENCES files ON DELETE SET NULL;
ALTER TABLE product_variants
    DROP CONSTRAINT product_variants_photo_file_id_fkey,
    ADD FOREIGN KEY (photo_file_id) REFERENCES files ON DELETE SET NULL;

ALTER TABLE product_version_files
    DROP CONSTRAINT product_version_files_file_id_fkey,
    DROP CONSTRAINT product_version_files_pkey,
    ADD COLUMN id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    ADD UNIQUE (product_version_id, file_id),
    ADD FOREIGN KEY (file_id) REFERENCES files ON DELETE CASCADE;

CREATE INDEX product_version_files_file_id ON product_version_files (file_id);
CREATE INDEX files_storage_key ON files (storage_key);
