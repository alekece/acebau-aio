-- Notifies the `record_changes` channel of each record a list shows that is added, changed or deleted, once its
-- transaction commits, with the payload `<table> <INSERT|UPDATE|DELETE> <id> <microseconds since 1970>`: the record's
-- table, what happened to it, its identifier and when its transaction began. A trigger's first argument names the
-- identifier's column when it is not `id`. Its second one names the table of the record a row belongs to, such as an
-- option's for one of its values: a change to the row then notifies that record as changed. Identical notifications
-- of one transaction arrive once.
CREATE FUNCTION notify_record_change() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
    changed jsonb := to_jsonb(CASE WHEN TG_OP = 'DELETE' THEN OLD ELSE NEW END);
    record_table text := coalesce(TG_ARGV[1], TG_TABLE_NAME);
BEGIN
    PERFORM pg_notify(
        'record_changes',
        concat_ws(
            ' ',
            record_table,
            CASE WHEN record_table = TG_TABLE_NAME THEN TG_OP ELSE 'UPDATE' END,
            changed ->> coalesce(TG_ARGV[0], 'id'),
            (extract(epoch FROM now()) * 1000000)::bigint
        )
    );

    RETURN NULL;
END
$$;

CREATE TRIGGER notify_record_change AFTER INSERT OR UPDATE OR DELETE ON environments
    FOR EACH ROW EXECUTE FUNCTION notify_record_change();
CREATE TRIGGER notify_record_change AFTER INSERT OR UPDATE OR DELETE ON machine_models
    FOR EACH ROW EXECUTE FUNCTION notify_record_change();
CREATE TRIGGER notify_record_change AFTER INSERT OR UPDATE OR DELETE ON machines
    FOR EACH ROW EXECUTE FUNCTION notify_record_change();
CREATE TRIGGER notify_record_change AFTER INSERT OR UPDATE OR DELETE ON referentials
    FOR EACH ROW EXECUTE FUNCTION notify_record_change();
CREATE TRIGGER notify_record_change AFTER INSERT OR UPDATE OR DELETE ON referential_entries
    FOR EACH ROW EXECUTE FUNCTION notify_record_change();
CREATE TRIGGER notify_record_change AFTER INSERT OR UPDATE OR DELETE ON suppliers
    FOR EACH ROW EXECUTE FUNCTION notify_record_change();
CREATE TRIGGER notify_record_change AFTER INSERT OR UPDATE OR DELETE ON materials
    FOR EACH ROW EXECUTE FUNCTION notify_record_change();
CREATE TRIGGER notify_record_change AFTER INSERT OR UPDATE OR DELETE ON filaments
    FOR EACH ROW EXECUTE FUNCTION notify_record_change();
CREATE TRIGGER notify_record_change AFTER INSERT OR UPDATE OR DELETE ON offers
    FOR EACH ROW EXECUTE FUNCTION notify_record_change();
CREATE TRIGGER notify_record_change AFTER INSERT OR UPDATE OR DELETE ON files
    FOR EACH ROW EXECUTE FUNCTION notify_record_change();
CREATE TRIGGER notify_record_change AFTER INSERT OR UPDATE OR DELETE ON printed_pieces
    FOR EACH ROW EXECUTE FUNCTION notify_record_change();
CREATE TRIGGER notify_record_change AFTER INSERT OR UPDATE OR DELETE ON printed_piece_versions
    FOR EACH ROW EXECUTE FUNCTION notify_record_change();
CREATE TRIGGER notify_record_change AFTER INSERT OR UPDATE OR DELETE ON print_profiles
    FOR EACH ROW EXECUTE FUNCTION notify_record_change();
CREATE TRIGGER notify_record_change AFTER INSERT OR UPDATE OR DELETE ON products
    FOR EACH ROW EXECUTE FUNCTION notify_record_change();
CREATE TRIGGER notify_record_change AFTER INSERT OR UPDATE OR DELETE ON product_versions
    FOR EACH ROW EXECUTE FUNCTION notify_record_change();
CREATE TRIGGER notify_record_change AFTER INSERT OR UPDATE OR DELETE ON product_version_files
    FOR EACH ROW EXECUTE FUNCTION notify_record_change('file_id');
CREATE TRIGGER notify_record_change AFTER INSERT OR UPDATE OR DELETE ON product_version_options
    FOR EACH ROW EXECUTE FUNCTION notify_record_change();
CREATE TRIGGER notify_record_change AFTER INSERT OR UPDATE OR DELETE ON product_version_option_values
    FOR EACH ROW EXECUTE FUNCTION notify_record_change('option_id', 'product_version_options');
CREATE TRIGGER notify_record_change AFTER INSERT OR UPDATE OR DELETE ON product_variants
    FOR EACH ROW EXECUTE FUNCTION notify_record_change();
CREATE TRIGGER notify_record_change AFTER INSERT OR UPDATE OR DELETE ON product_variant_values
    FOR EACH ROW EXECUTE FUNCTION notify_record_change('variant_id', 'product_variants');
