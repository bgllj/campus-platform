ALTER TABLE chat_rooms ADD COLUMN announcement_version bigint NOT NULL DEFAULT 1 CHECK(announcement_version>0);
ALTER TABLE chat_rooms ADD UNIQUE (id, team_id);
ALTER TABLE team_memberships ADD UNIQUE (id,team_id);
CREATE TABLE chat_messages (
    room_id uuid NOT NULL, team_id uuid NOT NULL, membership_id uuid NOT NULL,
    seq bigint NOT NULL CHECK(seq>0), client_id uuid NOT NULL,
    body text NOT NULL CHECK(char_length(body) BETWEEN 1 AND 1000),
    quote_seq bigint CHECK(quote_seq > 0 AND quote_seq < seq),
    sent_at timestamptz NOT NULL DEFAULT clock_timestamp(), hidden_at timestamptz,
    PRIMARY KEY (room_id,seq), UNIQUE(membership_id,client_id),
    FOREIGN KEY (room_id,team_id) REFERENCES chat_rooms(id,team_id),
    FOREIGN KEY (membership_id,team_id) REFERENCES team_memberships(id,team_id)
);
CREATE INDEX chat_expiry ON chat_messages(sent_at);
-- Evidence has its own lifecycle. A purge of the live message cannot drop an open case.
CREATE TABLE chat_reports (
    id uuid PRIMARY KEY, audit_id bigint GENERATED ALWAYS AS IDENTITY UNIQUE,
    room_id uuid NOT NULL REFERENCES chat_rooms,
    seq bigint NOT NULL CHECK(seq>0), reporter_id bigint NOT NULL REFERENCES users,
    kind text NOT NULL CHECK(kind IN ('fraud','contact','abuse','other')),
    evidence bytea, created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    review_due_at timestamptz NOT NULL DEFAULT clock_timestamp()+interval '30 days',
    resolved_at timestamptz, outcome text,
    CHECK (evidence IS NOT NULL OR resolved_at IS NOT NULL),
    UNIQUE(room_id,seq,reporter_id)
);
CREATE INDEX chat_cases_due ON chat_reports(review_due_at) WHERE resolved_at IS NULL;
CREATE INDEX chat_cases_expiry ON chat_reports(resolved_at) WHERE evidence IS NOT NULL;
CREATE INDEX chat_cases_mine ON chat_reports(reporter_id,created_at DESC);
