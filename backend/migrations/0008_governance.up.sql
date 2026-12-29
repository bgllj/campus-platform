-- Keep source IDs and encrypted evidence in place. Case metadata has its own audit namespace.
CREATE TABLE case_files (
    id uuid PRIMARY KEY,
    audit_id bigint GENERATED ALWAYS AS IDENTITY UNIQUE,
    topic text NOT NULL CHECK (topic IN ('recruitment','comment','message','user','other')),
    reporter_id bigint NOT NULL REFERENCES users,
    subject_id bigint REFERENCES users,
    team_id uuid REFERENCES teams,
    revision integer,
    comment_id uuid,
    explanation text NOT NULL CHECK (char_length(explanation) BETWEEN 1 AND 300),
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    assigned_to bigint REFERENCES users,
    assigned_at timestamptz,
    version bigint NOT NULL DEFAULT 1 CHECK(version>0),
    outcome text, resolved_at timestamptz,
    FOREIGN KEY (team_id,revision) REFERENCES recruitment_revisions,
    FOREIGN KEY (team_id,comment_id) REFERENCES comments(team_id,id),
    CHECK ((assigned_to IS NULL)=(assigned_at IS NULL)),
    CHECK ((resolved_at IS NULL)=(outcome IS NULL)),
    CHECK (assigned_to<>reporter_id AND assigned_to<>subject_id),
    CHECK ((topic='other')=(team_id IS NULL)),
    CHECK (subject_id IS NOT NULL OR topic IN ('other','message'))
);
CREATE INDEX cases_open ON case_files(created_at,id) WHERE resolved_at IS NULL;
CREATE INDEX cases_by_reporter ON case_files(reporter_id,created_at DESC);
CREATE UNIQUE INDEX open_user_report ON case_files(reporter_id,subject_id) WHERE topic='user' AND resolved_at IS NULL;

-- Backfill both queues, including closed cases. A purged source cannot be used to infer a user.
INSERT INTO case_files(id,topic,reporter_id,subject_id,team_id,revision,comment_id,explanation,created_at,outcome,resolved_at)
SELECT r.id,CASE WHEN r.comment_id IS NULL THEN 'recruitment' ELSE 'comment' END,
 r.reporter_id,coalesce(c.author_id,v.editor_id),r.team_id,r.revision,r.comment_id,r.explanation,r.created_at,r.outcome,r.resolved_at
FROM reports r JOIN recruitment_revisions v USING(team_id,revision) LEFT JOIN comments c ON c.id=r.comment_id;
INSERT INTO case_files(id,topic,reporter_id,subject_id,team_id,explanation,created_at,outcome,resolved_at)
SELECT r.id,'message',r.reporter_id,m.user_id,c.team_id,r.kind,r.created_at,r.outcome,r.resolved_at
FROM chat_reports r JOIN chat_rooms c ON c.id=r.room_id
LEFT JOIN chat_messages x ON x.room_id=r.room_id AND x.seq=r.seq
LEFT JOIN team_memberships m ON m.id=x.membership_id;

CREATE TABLE sanctions (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    case_id uuid NOT NULL UNIQUE REFERENCES case_files,
    subject_id bigint NOT NULL REFERENCES users, imposed_by bigint NOT NULL REFERENCES users,
    kind text NOT NULL CHECK(kind IN ('mute','ban')),
    reason text NOT NULL CHECK(char_length(reason) BETWEEN 1 AND 300),
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(), expires_at timestamptz,
    revoked_at timestamptz, revoked_by bigint REFERENCES users, revoke_reason text,
    CHECK ((kind='mute')=(expires_at IS NOT NULL)),
    CHECK (expires_at>created_at),
    CHECK (subject_id<>imposed_by AND subject_id<>revoked_by),
    CHECK ((revoked_at IS NULL)=(revoked_by IS NULL) AND (revoked_at IS NULL)=(revoke_reason IS NULL))
);
CREATE INDEX sanctions_active ON sanctions(subject_id,kind,expires_at) WHERE revoked_at IS NULL;
CREATE UNIQUE INDEX one_ban ON sanctions(subject_id) WHERE kind='ban' AND revoked_at IS NULL;

-- Keep the same recusal predicate in queue queries, claims, evidence access and reversals.
CREATE FUNCTION can_handle(f case_files, actor bigint) RETURNS boolean LANGUAGE sql STABLE AS $$
 SELECT actor <> f.reporter_id AND actor <> coalesce(f.subject_id,0)
 AND NOT EXISTS (SELECT FROM team_memberships WHERE team_id=f.team_id AND user_id=actor)
 AND NOT EXISTS (SELECT FROM recruitment_revisions WHERE team_id=f.team_id AND editor_id=actor)
$$;
CREATE VIEW case_overview AS
SELECT f.*, u.nickname AS subject, u.role='member' AS punishable,
 CASE WHEN f.topic='message' THEN r.review_due_at END AS due_at,
 CASE WHEN f.topic='message' THEN x.hidden_at IS NULL AND x.sent_at>now()-interval '90 days'
      WHEN f.topic='other' OR c.state IN ('paused','removed','dissolved') THEN false
      WHEN f.comment_id IS NOT NULL THEN m.state='visible'
      ELSE f.revision=c.revision END AS current_target,
 CASE WHEN c.state NOT IN ('paused','removed','dissolved') THEN
 CASE WHEN f.comment_id IS NOT NULL AND m.state='visible' THEN m.body
      WHEN f.comment_id IS NULL AND f.revision=c.revision THEN c.title END END AS excerpt
FROM case_files f LEFT JOIN users u ON u.id=f.subject_id
 LEFT JOIN team_catalogue c ON c.id=f.team_id
 LEFT JOIN comments m ON m.id=f.comment_id
 LEFT JOIN chat_reports r ON r.id=f.id
 LEFT JOIN chat_messages x ON x.room_id=r.room_id AND x.seq=r.seq;
