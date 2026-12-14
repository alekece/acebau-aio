-- The files of a product version, such as a notice, a visual or a label, each with a type, an entry of the file types;
-- deleting the entry empties the type of its files. Deleting a version deletes the list of its files.
CREATE TABLE product_version_files (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    product_version_id bigint NOT NULL REFERENCES product_versions ON DELETE CASCADE,
    file_id bigint NOT NULL REFERENCES files,
    file_type_id bigint,
    file_type_referential builtin_referential NOT NULL DEFAULT 'file_type' CHECK (file_type_referential = 'file_type'),
    FOREIGN KEY (file_type_id, file_type_referential) REFERENCES referential_entries (id, builtin)
        ON DELETE SET NULL (file_type_id)
);

CREATE INDEX product_version_files_product_version_id ON product_version_files (product_version_id);
CREATE INDEX product_version_files_file_type_id ON product_version_files (file_type_id);
CREATE INDEX product_version_files_file_id ON product_version_files (file_id);
