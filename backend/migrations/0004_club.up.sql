CREATE TABLE club_profile (
    id smallint PRIMARY KEY CHECK (id=1),
    intro text NOT NULL CHECK (char_length(intro) BETWEEN 1 AND 120),
    directions text NOT NULL CHECK (char_length(directions) BETWEEN 1 AND 100),
    recruiting boolean NOT NULL,
    steps text NOT NULL CHECK (char_length(steps) BETWEEN 1 AND 1000),
    channel text NOT NULL CHECK (char_length(channel) BETWEEN 1 AND 100),
    channel_url text NOT NULL DEFAULT '' CHECK (channel_url='' OR channel_url LIKE 'https://%'),
    version bigint NOT NULL DEFAULT 1 CHECK (version>0)
);
INSERT INTO club_profile(id,intro,directions,recruiting,steps,channel)
VALUES(1,'从第一行代码开始，找到并肩探索的伙伴。','编程学习 · 项目开发 · 组队参赛',false,
       '入会流程暂未公布，请留意下一次招新通知。','请关注计算机协会首页');

CREATE TABLE activities (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    public_id uuid NOT NULL UNIQUE,
    title text NOT NULL CHECK (char_length(title) BETWEEN 1 AND 80),
    description text NOT NULL,
    place text NOT NULL,
    eligibility text NOT NULL,
    starts_at timestamptz NOT NULL,
    ends_at timestamptz NOT NULL CHECK (ends_at>starts_at),
    mode text NOT NULL CHECK (mode IN ('none','external','form')),
    signup_start timestamptz,
    signup_end timestamptz,
    signup_url text NOT NULL DEFAULT '',
    questions jsonb NOT NULL CHECK (jsonb_typeof(questions)='array' AND jsonb_array_length(questions)<=12),
    team_keyword text NOT NULL,
    recap text NOT NULL,
    published boolean NOT NULL DEFAULT false,
    locked boolean NOT NULL DEFAULT false,
    version bigint NOT NULL DEFAULT 1 CHECK (version>0),
    CHECK ((mode='none' AND signup_start IS NULL AND signup_end IS NULL)
        OR (mode<>'none' AND signup_start IS NOT NULL AND signup_end IS NOT NULL
            AND signup_start<signup_end AND signup_end<=ends_at)),
    CHECK ((mode='external' AND signup_url LIKE 'https://%') OR (mode<>'external' AND signup_url='')),
    CHECK ((mode='form') = (jsonb_array_length(questions)>0)),
    CHECK (NOT locked OR mode='form')
);
CREATE INDEX activity_listing ON activities(starts_at,id) WHERE published;
CREATE INDEX activity_retention ON activities(ends_at) WHERE locked;

CREATE TABLE activity_registrations (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    activity_id bigint NOT NULL REFERENCES activities(id),
    user_id bigint NOT NULL REFERENCES users(id),
    nickname text NOT NULL CHECK (char_length(nickname) BETWEEN 1 AND 24),
    answers jsonb NOT NULL CHECK (jsonb_typeof(answers)='array' AND jsonb_array_length(answers) BETWEEN 1 AND 12),
    submitted_at timestamptz NOT NULL,
    UNIQUE(activity_id,user_id)
);
CREATE INDEX registrations_export ON activity_registrations(activity_id,id);
