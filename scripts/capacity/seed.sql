-- Loaded only into the throwaway database created by run.py. One sample per ordinal.
BEGIN;
INSERT INTO users(public_id,email_key,password_hash,nickname,role)
SELECT gen_random_uuid(), (9800000000+n)::text||'@qq.com','$argon2id$synthetic','样本'||n,
       CASE WHEN n=1 THEN 'admin' ELSE 'member' END
FROM generate_series(1,:size+2) n;

INSERT INTO teams(captain_id,capacity)
SELECT n+2,4 FROM generate_series(1,:size) n;
INSERT INTO chat_rooms(team_id,last_seq)
SELECT id,CASE WHEN captain_id=3 THEN :size ELSE 0 END FROM teams;
INSERT INTO team_memberships(team_id,user_id) SELECT id,captain_id FROM teams;
INSERT INTO team_memberships(team_id,user_id)
SELECT id,2 FROM teams WHERE captain_id=3;
INSERT INTO chat_messages(room_id,team_id,membership_id,seq,client_id,body)
SELECT c.id,c.team_id,m.id,n,gen_random_uuid(),'组内讨论示例'
FROM chat_rooms c JOIN team_memberships m USING(team_id)
CROSS JOIN generate_series(1,:size) n WHERE m.user_id=3;
INSERT INTO recruitments(team_id,creator_id,published_at,closed_at)
SELECT id,captain_id,now()-captain_id*interval '1 minute',
       CASE WHEN captain_id%5=0 THEN now() END FROM teams;
INSERT INTO recruitment_revisions(team_id,revision,editor_id,title,category,skills,tasks,schedule,deadline,capacity_snapshot)
SELECT id,1,captain_id,'校园项目'||captain_id,
       CASE WHEN captain_id%2=1 THEN 'project' ELSE 'study' END,
       CASE WHEN captain_id%10=3 THEN 'Qt' ELSE 'Rust' END,
       '协同开发桌面小工具','周末',now()+interval '7 days',4 FROM teams;

INSERT INTO tool_submissions(id,author_id,name,url,url_key,experience,state)
SELECT gen_random_uuid(),n+2,'开发助手'||n,'https://example.invalid/'||n,
       'example.invalid/'||n,'用于本地测试','approved' FROM generate_series(1,:size) n;
INSERT INTO tools(submission_id,name,url,url_key,category,summary,tags,scenario,steps,fee,
                  requires_login,featured_rank,checked_by,checked_at)
SELECT id,name,url,url_key,'development','调试请求',
       ARRAY[CASE WHEN author_id%10=3 THEN '接口测试' ELSE '软件开发' END],
       '学习','先阅读指南','免费',false,
       CASE WHEN author_id<6 THEN author_id-2 END,1,now()-author_id*interval '1 minute'
FROM tool_submissions;
INSERT INTO activities(public_id,title,description,place,eligibility,starts_at,ends_at,mode,
                       questions,team_keyword,recap,published)
SELECT gen_random_uuid(),'分享会'||n,'测试场次','机房','全校',
       now()+n*interval '1 hour',now()+(n+1)*interval '1 hour','none','[]','Qt','',true
FROM generate_series(1,3*:size/100) n;
INSERT INTO case_files(id,topic,reporter_id,explanation,created_at)
SELECT gen_random_uuid(),'other',n+2,'排版问题',now()-n*interval '1 minute'
FROM generate_series(1,:size) n;
COMMIT;
ANALYZE;
