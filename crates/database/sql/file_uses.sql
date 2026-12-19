SELECT file_id, 'printed_piece_model' AS kind, printed_piece_id AS parent_id,
       id AS version_id, NULL::bigint AS variant_id, 'printed_piece_version' AS entity_kind, id AS entity_id
FROM printed_piece_versions
WHERE file_id IS NOT NULL
UNION ALL
SELECT model_file_id, 'product_model', product_id, id, NULL, 'product_version', id
FROM product_versions
WHERE model_file_id IS NOT NULL
UNION ALL
SELECT attachment.file_id, 'product_attachment', version.product_id, version.id, NULL, 'product_version', version.id
FROM product_version_files AS attachment
JOIN product_versions AS version ON version.id = attachment.product_version_id
UNION ALL
SELECT variant.photo_file_id, 'variant_photo', version.product_id, version.id, variant.id, 'variant', variant.id
FROM product_variants AS variant
JOIN product_versions AS version ON version.id = variant.product_version_id
WHERE variant.photo_file_id IS NOT NULL
