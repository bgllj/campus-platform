-- Preserve stable internal IDs even after an account is anonymised.
CREATE TABLE audit_events (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    request_id uuid NOT NULL,
    actor_id bigint NOT NULL CHECK (actor_id > 0),
    action text NOT NULL CHECK (action ~ '^[a-z][a-z0-9_.]{0,63}$'),
    resource_type text NOT NULL CHECK (resource_type ~ '^[a-z][a-z0-9_]{0,31}$'),
    resource_id bigint NOT NULL CHECK (resource_id > 0),
    resource_version bigint CHECK (resource_version > 0),
    case_id bigint CHECK (case_id > 0),
    reason_code text NOT NULL CHECK (reason_code ~ '^[A-Z][A-Z0-9_]{0,63}$'),
    created_at timestamptz NOT NULL DEFAULT statement_timestamp()
);

CREATE FUNCTION reject_audit_mutation() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    RAISE EXCEPTION 'audit events are append-only' USING ERRCODE = '42501';
END;
$$;

CREATE TRIGGER audit_events_append_only
BEFORE UPDATE OR DELETE OR TRUNCATE ON audit_events
FOR EACH STATEMENT EXECUTE FUNCTION reject_audit_mutation();
