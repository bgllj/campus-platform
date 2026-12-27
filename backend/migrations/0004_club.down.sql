DO $$
BEGIN
    LOCK TABLE activities, activity_registrations, club_profile IN ACCESS EXCLUSIVE MODE;
    IF EXISTS (SELECT 1 FROM activities) OR EXISTS (SELECT 1 FROM club_profile WHERE version>1) THEN
        RAISE EXCEPTION 'Club data exists. Back up and review before rollback.';
    END IF;
END $$;
DROP TABLE activity_registrations;
DROP TABLE activities;
DROP TABLE club_profile;
