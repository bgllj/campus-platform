-- Intended for empty disposable databases only. Never discard an audit trail.
LOCK TABLE audit_events IN ACCESS EXCLUSIVE MODE;
DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM audit_events) THEN
        RAISE EXCEPTION 'cannot revert a populated audit table';
    END IF;
END;
$$;
DROP TABLE audit_events;
DROP FUNCTION reject_audit_mutation();
