CREATE TABLE users (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    public_id uuid NOT NULL UNIQUE,
    email_key text NOT NULL UNIQUE CHECK (email_key ~ '^[1-9][0-9]{0,63}@qq[.]com$'),
    password_hash text NOT NULL CHECK (password_hash LIKE '$argon2id$%'),
    nickname text NOT NULL CHECK (char_length(nickname) BETWEEN 1 AND 24),
    role text NOT NULL DEFAULT 'member' CHECK (role IN ('member','admin')),
    status text NOT NULL DEFAULT 'active' CHECK (status IN ('active','banned')),
    verified_at timestamptz NOT NULL DEFAULT statement_timestamp(),
    avatar_consent_at timestamptz,
    avatar_permission uuid,
    avatar_retry_at timestamptz,
    created_at timestamptz NOT NULL DEFAULT statement_timestamp(),
    updated_at timestamptz NOT NULL DEFAULT statement_timestamp(),
    version bigint NOT NULL DEFAULT 1 CHECK (version > 0),
    CHECK ((avatar_permission IS NULL) = (avatar_consent_at IS NULL)),
    UNIQUE (id, avatar_permission)
);

CREATE TABLE verification_codes (
    email_key text NOT NULL CHECK (email_key ~ '^[1-9][0-9]{0,63}@qq[.]com$'),
    purpose text NOT NULL CHECK (purpose IN ('register','reset')),
    code_mac bytea NOT NULL CHECK (octet_length(code_mac)=32),
    attempts smallint NOT NULL DEFAULT 0 CHECK (attempts BETWEEN 0 AND 5),
    created_at timestamptz NOT NULL DEFAULT statement_timestamp(),
    expires_at timestamptz NOT NULL DEFAULT statement_timestamp() + interval '5 minutes',
    consumed_at timestamptz,
    PRIMARY KEY(email_key, purpose),
    CHECK (expires_at > created_at)
);
CREATE INDEX verification_expiry ON verification_codes (expires_at);

CREATE TABLE sessions (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    user_id bigint NOT NULL REFERENCES users(id),
    token_digest bytea NOT NULL UNIQUE CHECK (octet_length(token_digest)=32),
    created_at timestamptz NOT NULL DEFAULT statement_timestamp(),
    last_seen_at timestamptz NOT NULL DEFAULT statement_timestamp(),
    expires_at timestamptz NOT NULL DEFAULT statement_timestamp() + interval '7 days',
    revoked_at timestamptz,
    CHECK (expires_at > created_at)
);
CREATE INDEX sessions_user ON sessions (user_id, id DESC) WHERE revoked_at IS NULL;
CREATE INDEX sessions_expiry ON sessions (expires_at);

CREATE TABLE avatar_cache (
    user_id bigint PRIMARY KEY,
    permission uuid NOT NULL,
    opaque_key uuid NOT NULL UNIQUE,
    jpeg bytea NOT NULL CHECK (octet_length(jpeg) BETWEEN 1 AND 65536),
    created_at timestamptz NOT NULL DEFAULT statement_timestamp(),
    expires_at timestamptz NOT NULL DEFAULT statement_timestamp() + interval '24 hours',
    FOREIGN KEY (user_id, permission) REFERENCES users(id, avatar_permission) ON DELETE CASCADE
);
CREATE INDEX avatar_expiry ON avatar_cache (expires_at);
