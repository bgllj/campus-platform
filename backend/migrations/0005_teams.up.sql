CREATE TABLE teams (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    audit_id bigint GENERATED ALWAYS AS IDENTITY UNIQUE,
    captain_id bigint NOT NULL REFERENCES users,
    capacity integer NOT NULL CHECK (capacity BETWEEN 2 AND 100),
    version bigint NOT NULL DEFAULT 1 CHECK(version>0),
    dissolved_at timestamptz
);
CREATE TABLE chat_rooms (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    team_id uuid NOT NULL UNIQUE REFERENCES teams,
    last_seq bigint NOT NULL DEFAULT 0 CHECK(last_seq>=0),
    announcement text, archived_at timestamptz
);
CREATE TABLE team_memberships (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    team_id uuid NOT NULL REFERENCES teams,
    user_id bigint NOT NULL REFERENCES users,
    joined_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    join_seq bigint NOT NULL DEFAULT 0 CHECK(join_seq>=0),
    last_read_seq bigint NOT NULL DEFAULT 0 CHECK(last_read_seq>=join_seq),
    muted_until timestamptz, ended_at timestamptz,
    end_reason text CHECK(end_reason IN ('left','removed','dissolved')),
    CHECK ((ended_at IS NULL)=(end_reason IS NULL)),
    UNIQUE(team_id,user_id,id)
);
CREATE UNIQUE INDEX active_membership ON team_memberships(team_id,user_id) WHERE ended_at IS NULL;
CREATE INDEX my_teams ON team_memberships(user_id,joined_at DESC) WHERE ended_at IS NULL;

CREATE TABLE recruitments (
    team_id uuid PRIMARY KEY REFERENCES teams,
    creator_id bigint NOT NULL REFERENCES users,
    current_revision integer NOT NULL DEFAULT 1,
    published_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    closed_at timestamptz, removed_at timestamptz, removal_reason text
);
CREATE INDEX recruitment_feed ON recruitments(published_at DESC,team_id DESC)
 WHERE closed_at IS NULL AND removed_at IS NULL;
CREATE TABLE recruitment_revisions (
    team_id uuid NOT NULL REFERENCES recruitments,
    revision integer NOT NULL CHECK(revision>0),
    editor_id bigint NOT NULL REFERENCES users,
    title text NOT NULL CHECK(char_length(btrim(title)) BETWEEN 1 AND 60),
    category text NOT NULL CHECK(category IN ('competition','project','study')),
    skills text NOT NULL CHECK(char_length(btrim(skills)) BETWEEN 1 AND 200),
    tasks text NOT NULL CHECK(char_length(btrim(tasks)) BETWEEN 1 AND 2000),
    schedule text NOT NULL CHECK(char_length(btrim(schedule)) BETWEEN 1 AND 200),
    deadline timestamptz NOT NULL,
    capacity_snapshot integer NOT NULL CHECK(capacity_snapshot BETWEEN 2 AND 100),
    review text NOT NULL DEFAULT 'pending' CHECK(review IN ('pending','approved','removed')),
    updated_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY(team_id,revision)
);
ALTER TABLE recruitments ADD FOREIGN KEY(team_id,current_revision)
 REFERENCES recruitment_revisions(team_id,revision) DEFERRABLE INITIALLY DEFERRED;
CREATE INDEX deadline_sweep ON recruitment_revisions(deadline);
CREATE INDEX pending_review ON recruitment_revisions(updated_at) WHERE review='pending';
CREATE TABLE review_events (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    team_id uuid NOT NULL, revision integer NOT NULL,
    actor_id bigint NOT NULL REFERENCES users,
    action text NOT NULL CHECK(action IN ('approved','removed')),
    reason text NOT NULL CHECK(char_length(reason) BETWEEN 1 AND 300),
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    FOREIGN KEY(team_id,revision) REFERENCES recruitment_revisions
);

-- Both member writes and capacity changes serialize on the parent.
CREATE FUNCTION check_team_size() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE tid uuid; t teams; n int; captain_active boolean;
BEGIN
  IF TG_TABLE_NAME='teams' THEN tid:=NEW.id;
  ELSIF TG_OP='DELETE' THEN tid:=OLD.team_id;
  ELSE
    tid:=NEW.team_id;
    IF TG_OP='UPDATE' AND (OLD.team_id,OLD.user_id)<>(NEW.team_id,NEW.user_id) THEN
      RAISE EXCEPTION 'immutable membership';
    END IF;
  END IF;
  SELECT * INTO t FROM teams WHERE id=tid FOR UPDATE;
  SELECT count(*),bool_or(user_id=t.captain_id) INTO n,captain_active
    FROM team_memberships WHERE team_id=tid AND ended_at IS NULL;
  IF (t.dissolved_at IS NULL AND (captain_active IS NOT TRUE OR n>t.capacity))
     OR (t.dissolved_at IS NOT NULL AND n<>0) THEN
    RAISE EXCEPTION 'invalid team size or captain' USING ERRCODE='23514';
  END IF;
  RETURN NULL;
END $$;
CREATE CONSTRAINT TRIGGER valid_team AFTER INSERT OR UPDATE ON teams
 DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION check_team_size();
CREATE CONSTRAINT TRIGGER valid_members AFTER INSERT OR UPDATE OR DELETE ON team_memberships
 DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION check_team_size();

CREATE TABLE applications (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(), team_id uuid NOT NULL REFERENCES teams,
    applicant_id bigint NOT NULL REFERENCES users,
    intro text NOT NULL CHECK(char_length(btrim(intro)) BETWEEN 1 AND 1000),
    skills text NOT NULL CHECK(char_length(btrim(skills)) BETWEEN 1 AND 1000),
    reason text NOT NULL CHECK(char_length(btrim(reason)) BETWEEN 1 AND 1000),
    state text NOT NULL DEFAULT 'pending' CHECK(state IN ('pending','approved','rejected','withdrawn','expired','cancelled')),
    version bigint NOT NULL DEFAULT 1, created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    decided_by bigint REFERENCES users, decided_at timestamptz, membership_id uuid UNIQUE,
    FOREIGN KEY(team_id,applicant_id,membership_id) REFERENCES team_memberships(team_id,user_id,id),
    CHECK ((state='approved')=(membership_id IS NOT NULL)),
    CHECK ((state='pending')=(decided_at IS NULL))
);
CREATE UNIQUE INDEX one_pending ON applications(team_id,applicant_id) WHERE state='pending';
CREATE INDEX review_applications ON applications(team_id,state,created_at);
CREATE INDEX my_applications ON applications(applicant_id,created_at DESC);

CREATE TABLE notifications (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(), recipient_id bigint NOT NULL REFERENCES users,
    team_id uuid NOT NULL REFERENCES teams, kind text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(), read_at timestamptz
);
CREATE INDEX inbox ON notifications(recipient_id,created_at DESC,id DESC);

CREATE TABLE comments (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),team_id uuid NOT NULL REFERENCES recruitments,
    author_id bigint NOT NULL REFERENCES users,
    root_id uuid,reply_to_id uuid,
    body text NOT NULL CHECK(char_length(btrim(body)) BETWEEN 1 AND 1000),
    state text NOT NULL DEFAULT 'visible' CHECK(state IN ('visible','deleted','hidden')),
    pinned_at timestamptz, created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    UNIQUE(team_id,id),
    FOREIGN KEY(team_id,root_id) REFERENCES comments(team_id,id),
    FOREIGN KEY(team_id,reply_to_id) REFERENCES comments(team_id,id),
    CHECK ((root_id IS NULL)=(reply_to_id IS NULL)),
    CHECK (pinned_at IS NULL OR (root_id IS NULL AND state='visible'))
);
CREATE FUNCTION validate_reply() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  IF NEW.root_id IS NOT NULL AND NOT EXISTS (
    SELECT 1 FROM comments r JOIN comments p ON p.id=NEW.reply_to_id
    WHERE r.id=NEW.root_id AND r.root_id IS NULL AND p.state='visible'
    AND coalesce(p.root_id,p.id)=r.id
  ) THEN RAISE EXCEPTION 'invalid reply' USING ERRCODE='23514'; END IF;
  RETURN NEW;
END $$;
CREATE TRIGGER valid_reply BEFORE INSERT OR UPDATE OF root_id,reply_to_id ON comments
 FOR EACH ROW EXECUTE FUNCTION validate_reply();
CREATE INDEX discussion ON comments(team_id,root_id,pinned_at DESC NULLS LAST,created_at DESC,id DESC);
CREATE TABLE comment_likes (
    comment_id uuid NOT NULL REFERENCES comments, user_id bigint NOT NULL REFERENCES users,
    PRIMARY KEY(comment_id,user_id)
);
-- Immutable revision / comment references limit evidence to the reported item.
CREATE TABLE reports (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    audit_id bigint GENERATED ALWAYS AS IDENTITY UNIQUE,
    team_id uuid NOT NULL, revision integer NOT NULL, comment_id uuid,
    reporter_id bigint NOT NULL REFERENCES users,
    explanation text NOT NULL CHECK(char_length(explanation) BETWEEN 1 AND 300),
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    resolved_at timestamptz, resolved_by bigint REFERENCES users, outcome text,
    FOREIGN KEY(team_id,revision) REFERENCES recruitment_revisions,
    FOREIGN KEY(team_id,comment_id) REFERENCES comments(team_id,id)
);
CREATE INDEX open_cases ON reports(created_at) WHERE resolved_at IS NULL;
CREATE UNIQUE INDEX one_report ON reports(reporter_id,team_id,revision,comment_id)
 NULLS NOT DISTINCT WHERE resolved_at IS NULL;
CREATE TABLE idempotency_keys (
    user_id bigint NOT NULL REFERENCES users, operation text NOT NULL,
    key uuid NOT NULL, body_digest bytea NOT NULL, resource_id uuid NOT NULL,
    expires_at timestamptz NOT NULL DEFAULT now()+interval '24 hours',
    PRIMARY KEY(user_id,operation,key)
);
CREATE INDEX key_expiry ON idempotency_keys(expires_at);

CREATE VIEW team_catalogue AS
SELECT t.id,t.captain_id,t.audit_id,t.capacity,t.version,m.member_count,t.capacity-m.member_count vacancies,
 r.creator_id,r.published_at,r.closed_at IS NOT NULL AS closed,r.removed_at IS NOT NULL AS removed,
 r.removal_reason,v.revision,v.editor_id,v.review,v.title,v.category,v.skills,v.tasks,v.schedule,
 v.updated_at,v.deadline,v.deadline<=statement_timestamp() AS expired,
 u.nickname AS captain,u.public_id AS captain_public,author.nickname AS creator,
 '/api/v1/avatars/'||av.opaque_key::text AS avatar_path,
 CASE WHEN t.dissolved_at IS NOT NULL THEN 'dissolved'
      WHEN r.removed_at IS NOT NULL THEN 'removed'
      WHEN u.status<>'active' THEN 'paused'
      WHEN r.closed_at IS NOT NULL THEN 'closed'
      WHEN v.deadline<=statement_timestamp() THEN 'expired'
      WHEN m.member_count>=t.capacity THEN 'full' ELSE 'open' END AS state
FROM teams t JOIN recruitments r ON r.team_id=t.id
 JOIN recruitment_revisions v ON (v.team_id,v.revision)=(t.id,r.current_revision)
 JOIN users u ON u.id=t.captain_id JOIN users author ON author.id=r.creator_id
 LEFT JOIN avatar_cache av ON av.user_id=u.id AND av.expires_at>statement_timestamp() AND u.status='active'
 CROSS JOIN LATERAL (SELECT count(*)::integer member_count FROM team_memberships
                       WHERE team_id=t.id AND ended_at IS NULL) m;
