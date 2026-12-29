DO $$ BEGIN
 IF EXISTS (SELECT FROM chat_messages) OR EXISTS (SELECT FROM chat_reports)
    OR EXISTS (SELECT FROM chat_rooms WHERE announcement_version>1 OR last_seq>0)
    OR EXISTS (SELECT FROM team_memberships WHERE muted_until IS NOT NULL) THEN
    RAISE EXCEPTION 'chat data present; rollback refused';
 END IF;
END $$;
DROP TABLE chat_reports, chat_messages;
ALTER TABLE team_memberships DROP CONSTRAINT team_memberships_id_team_id_key;
ALTER TABLE chat_rooms DROP CONSTRAINT chat_rooms_id_team_id_key, DROP COLUMN announcement_version;
