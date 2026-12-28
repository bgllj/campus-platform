DO $$ BEGIN
 IF EXISTS(SELECT 1 FROM teams) OR EXISTS(SELECT 1 FROM idempotency_keys)
 THEN RAISE EXCEPTION 'Refusing to drop team data'; END IF;
END $$;
DROP VIEW team_catalogue;
DROP TABLE reports,comment_likes,comments,notifications,applications,review_events,
 recruitment_revisions,recruitments,chat_rooms,team_memberships,teams,idempotency_keys;
DROP FUNCTION validate_reply(),check_team_size();
