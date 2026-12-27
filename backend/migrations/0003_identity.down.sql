-- Rehearsal on an empty test database only.
LOCK TABLE users, sessions, verification_codes, avatar_cache IN ACCESS EXCLUSIVE MODE;
DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM users) OR EXISTS (SELECT 1 FROM verification_codes) THEN
        RAISE EXCEPTION 'cannot revert a populated identity database';
    END IF;
END;
$$;
DROP TABLE avatar_cache, sessions, verification_codes, users;
