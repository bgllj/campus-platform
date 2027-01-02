#!/usr/bin/env bash
source "$(dirname "$0")/common.sh"
read -r -p '已核实的首位管理员 UUID：' uid
[[ $uid =~ ^[a-f0-9]{8}-[a-f0-9]{4}-[a-f0-9]{4}-[a-f0-9]{4}-[a-f0-9]{12}$ ]] || exit 2
pg <<SQL
BEGIN;
LOCK TABLE users IN SHARE ROW EXCLUSIVE MODE;
DO \$\$
DECLARE chosen bigint;
BEGIN
  IF EXISTS (SELECT FROM users WHERE role IN ('admin','super_admin')) THEN RAISE EXCEPTION '管理员已存在'; END IF;
  UPDATE users SET role='admin',version=version+1,updated_at=now()
    WHERE public_id='$uid' AND status='active' AND role='member' RETURNING id INTO STRICT chosen;
  DELETE FROM sessions WHERE user_id=chosen;
  INSERT INTO audit_events(request_id,actor_id,action,resource_type,resource_id,reason_code)
    VALUES(gen_random_uuid(),chosen,'admin.bootstrap','user',chosen,'OFFLINE_APPROVAL');
END \$\$;
COMMIT;
SQL
