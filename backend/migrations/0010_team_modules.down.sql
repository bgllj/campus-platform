LOCK TABLE team_modules IN ACCESS EXCLUSIVE MODE;
DO $$
BEGIN
    IF EXISTS (SELECT FROM team_modules WHERE version > 1
        OR code NOT IN ('competition','project','study','carpool')) THEN
        RAISE EXCEPTION 'cannot discard configured team modules';
    END IF;
END $$;
ALTER TABLE recruitment_revisions
    DROP CONSTRAINT recruitment_module_fk,
    ADD CONSTRAINT recruitment_revisions_category_check
        CHECK (category IN ('competition','project','study','carpool'));
DROP TABLE team_modules;
