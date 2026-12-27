CREATE INDEX audit_events_resource_history
    ON audit_events (resource_type, resource_id, created_at DESC, id DESC);
CREATE INDEX audit_events_request ON audit_events (request_id);
