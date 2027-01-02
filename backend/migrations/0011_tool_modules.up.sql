-- Preserve existing category codes, tool versions and previously shared links.
CREATE TABLE tool_modules (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    code text NOT NULL UNIQUE,
    name text NOT NULL CHECK (char_length(btrim(name)) BETWEEN 1 AND 12),
    description text NOT NULL CHECK (char_length(description) <= 100),
    position integer NOT NULL CHECK (position BETWEEN 0 AND 9999),
    enabled boolean NOT NULL,
    version bigint NOT NULL DEFAULT 1 CHECK (version > 0)
);
CREATE UNIQUE INDEX tool_module_names ON tool_modules(lower(name));
INSERT INTO tool_modules(code,name,description,position,enabled) VALUES
    ('development','开发调试','编写代码、调试接口与排查问题。',10,true),
    ('contest','竞赛学习','查找练习、学习和备赛工具。',20,true),
    ('collaboration','文档协作','撰写文档、整理资料与团队协作。',30,true);

ALTER TABLE tools
    DROP CONSTRAINT tools_category_check,
    ADD CONSTRAINT tool_module_fk FOREIGN KEY(category) REFERENCES tool_modules(code);
