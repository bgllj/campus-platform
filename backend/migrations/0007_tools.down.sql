LOCK TABLE tool_submissions,tools,tool_events,tool_feedback IN ACCESS EXCLUSIVE MODE;
DO $$ BEGIN
 IF EXISTS (SELECT FROM tool_submissions) OR EXISTS (SELECT FROM tools)
    OR EXISTS (SELECT FROM tool_events) OR EXISTS (SELECT FROM tool_feedback) THEN
    RAISE EXCEPTION 'tool data present; rollback refused';
 END IF;
END $$;
DROP TABLE tool_feedback,tool_events,tools,tool_submissions;
