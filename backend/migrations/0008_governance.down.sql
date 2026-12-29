LOCK TABLE case_files,sanctions IN ACCESS EXCLUSIVE MODE;
DO $$ BEGIN
 IF EXISTS(SELECT FROM sanctions) OR EXISTS(SELECT FROM case_files WHERE version>1 OR topic IN ('user','other')) THEN
   RAISE EXCEPTION 'case history present; rollback refused';
 END IF;
END $$;
DROP VIEW case_overview;
DROP FUNCTION can_handle(case_files,bigint);
DROP TABLE sanctions,case_files;
