-- Pending suggestions are private. Only an independently checked entry may be listed.
CREATE TABLE tool_submissions (
    id uuid PRIMARY KEY,
    audit_id bigint GENERATED ALWAYS AS IDENTITY UNIQUE,
    author_id bigint NOT NULL REFERENCES users,
    name text NOT NULL CHECK (char_length(btrim(name)) BETWEEN 1 AND 60),
    url text NOT NULL CHECK (url LIKE 'https://%' AND octet_length(url)<=1200),
    url_key text NOT NULL,
    experience text NOT NULL CHECK (char_length(btrim(experience)) BETWEEN 1 AND 500),
    state text NOT NULL DEFAULT 'pending' CHECK (state IN ('pending','approved','returned')),
    reason text, version bigint NOT NULL DEFAULT 1 CHECK(version>0),
    updated_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    CHECK ((state='returned')=(reason IS NOT NULL))
);
CREATE UNIQUE INDEX one_pending_tool ON tool_submissions(author_id,url_key) WHERE state='pending';
CREATE INDEX suggestions_by_author ON tool_submissions(author_id,updated_at DESC);
CREATE INDEX suggestions_queue ON tool_submissions(updated_at) WHERE state='pending';
CREATE INDEX suggestions_url ON tool_submissions(url_key) WHERE state='pending';

CREATE TABLE tools (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    submission_id uuid NOT NULL UNIQUE REFERENCES tool_submissions,
    audit_id bigint GENERATED ALWAYS AS IDENTITY UNIQUE,
    name text NOT NULL CHECK (char_length(btrim(name)) BETWEEN 1 AND 60),
    url text NOT NULL CHECK (url LIKE 'https://%' AND octet_length(url)<=1200),
    url_key text NOT NULL UNIQUE,
    category text NOT NULL CHECK(category IN ('development','contest','collaboration')),
    summary text NOT NULL CHECK(char_length(btrim(summary)) BETWEEN 1 AND 100),
    tags text[] NOT NULL CHECK(cardinality(tags) BETWEEN 1 AND 6),
    scenario text NOT NULL CHECK(char_length(btrim(scenario)) BETWEEN 1 AND 300),
    steps text NOT NULL CHECK(char_length(btrim(steps)) BETWEEN 1 AND 600),
    fee text NOT NULL CHECK(char_length(btrim(fee)) BETWEEN 1 AND 40),
    requires_login boolean NOT NULL,
    featured_rank integer UNIQUE CHECK(featured_rank BETWEEN 1 AND 3),
    listed boolean NOT NULL DEFAULT true,
    checked_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    checked_by bigint NOT NULL REFERENCES users,
    version bigint NOT NULL DEFAULT 1 CHECK(version>0),
    CHECK (listed OR featured_rank IS NULL)
);
CREATE INDEX tools_public ON tools(featured_rank,checked_at DESC,id) WHERE listed;
CREATE INDEX tools_category ON tools(category,checked_at DESC) WHERE listed;

-- Keep the reasons separate from the structured audit trail. Each decision refers
-- to the exact submission round or catalogue version the reviewer saw.
CREATE TABLE tool_events (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    submission_id uuid NOT NULL REFERENCES tool_submissions,
    actor_id bigint NOT NULL REFERENCES users,
    version bigint NOT NULL CHECK(version>0),
    action text NOT NULL CHECK(action IN ('approved','returned','updated','unlisted','restored')),
    reason text NOT NULL CHECK(char_length(btrim(reason)) BETWEEN 1 AND 300),
    created_at timestamptz NOT NULL DEFAULT clock_timestamp()
);
CREATE INDEX tool_decisions ON tool_events(submission_id,id DESC);
CREATE TABLE tool_feedback (
    id uuid PRIMARY KEY,
    audit_id bigint GENERATED ALWAYS AS IDENTITY UNIQUE,
    tool_id uuid NOT NULL REFERENCES tools,
    version bigint NOT NULL CHECK(version>0),
    reporter_id bigint NOT NULL REFERENCES users,
    name text NOT NULL, url text NOT NULL,
    problem text NOT NULL CHECK(char_length(btrim(problem)) BETWEEN 1 AND 300),
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    outcome text, resolved_at timestamptz, resolved_by bigint REFERENCES users,
    CHECK ((resolved_at IS NULL)=(outcome IS NULL) AND (resolved_at IS NULL)=(resolved_by IS NULL)),
    CHECK (resolved_by<>reporter_id)
);
CREATE UNIQUE INDEX one_tool_feedback ON tool_feedback(tool_id,version,reporter_id) WHERE resolved_at IS NULL;
CREATE INDEX open_tool_feedback ON tool_feedback(created_at) WHERE resolved_at IS NULL;
CREATE INDEX feedback_by_reporter ON tool_feedback(reporter_id,created_at DESC);
