CREATE TABLE team_modules (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    code text NOT NULL UNIQUE,
    name text NOT NULL CHECK (char_length(btrim(name)) BETWEEN 1 AND 12),
    description text NOT NULL CHECK (char_length(description) <= 100),
    position integer NOT NULL CHECK (position BETWEEN 0 AND 9999),
    enabled boolean NOT NULL,
    version bigint NOT NULL DEFAULT 1 CHECK (version > 0)
);
CREATE UNIQUE INDEX team_module_names ON team_modules(lower(name));
INSERT INTO team_modules(code,name,description,position,enabled) VALUES
    ('competition','比赛','找赛友，组建参赛队伍。',10,true),
    ('project','项目开发','一起做项目，寻找互补的技能。',20,true),
    ('study','学习小组','约定学习计划，相互督促。',30,true),
    ('carpool','校园拼车','一起打车或有车同行，按路线和时间找同伴。',5,true);

ALTER TABLE recruitment_revisions
    DROP CONSTRAINT recruitment_revisions_category_check,
    ADD CONSTRAINT recruitment_module_fk FOREIGN KEY(category) REFERENCES team_modules(code);
