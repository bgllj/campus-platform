#!/usr/bin/env bash
# Run offline after verifying account ownership. Never infer an owner from account order.
source "$(dirname "$0")/common.sh"
read -r -p '输入已核实的负责人账号 UUID ' uid
[[ $uid =~ ^[a-f0-9]{8}-[a-f0-9]{4}-[a-f0-9]{4}-[a-f0-9]{4}-[a-f0-9]{12}$ ]] || exit 2
read -r -p '核对无误后再次输入完整 UUID ' confirm
[[ $confirm == "$uid" ]] || exit 2
pg <<SQL
BEGIN;
LOCK TABLE users IN SHARE ROW EXCLUSIVE MODE;
DO \$\$
DECLARE chosen bigint; ver bigint;
BEGIN
  IF EXISTS (SELECT FROM users WHERE role='super_admin') THEN
    RAISE EXCEPTION '已有超级管理员，请通过角色管理任免';
  END IF;
  UPDATE users u SET role='super_admin',version=version+1,updated_at=now()
    WHERE u.public_id='$uid' AND u.status='active'
    AND NOT EXISTS (SELECT FROM sanctions WHERE subject_id=u.id AND revoked_at IS NULL
                    AND (expires_at IS NULL OR expires_at>now()))
    RETURNING id,version INTO STRICT chosen,ver;
  UPDATE sessions SET revoked_at=clock_timestamp() WHERE user_id=chosen AND revoked_at IS NULL;
  INSERT INTO audit_events(request_id,actor_id,action,resource_type,resource_id,resource_version,reason_code)
    VALUES(gen_random_uuid(),chosen,'role.bootstrap','user',chosen,ver,'OFFLINE_APPROVAL');
END \$\$;
COMMIT;
SQL
