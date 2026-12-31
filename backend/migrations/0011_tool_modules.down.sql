LOCK TABLE tool_modules IN ACCESS EXCLUSIVE MODE;
DO $$
BEGIN
    IF (SELECT count(*) FROM tool_modules) <> 3 OR EXISTS (
        SELECT FROM tool_modules WHERE version <> 1
        OR code NOT IN ('development','contest','collaboration')
    ) THEN
        RAISE EXCEPTION 'cannot discard configured tool modules';
    END IF;
END $$;
ALTER TABLE tools
    DROP CONSTRAINT tool_module_fk,
    ADD CONSTRAINT tools_category_check CHECK (category IN ('development','contest','collaboration'));
DROP TABLE tool_modules;
