"""仅用于独立、无业务数据的 ca11lab；不接受外部地址。"""
import asyncio
import json
import os
import secrets
import ssl
import subprocess
import sys
import time
from pathlib import Path

import aiohttp
from argon2 import PasswordHasher

sys.path.insert(0, str(Path('scripts/capacity').resolve()))
from run import READS, check, distribution

DB = 'ca11lab-db-1'
ORIGIN = 'https://campus.test'
BASE = 'https://127.0.0.1:8443'
SSL = ssl.create_default_context(cafile='deploy/private/tls/fullchain.pem')


def sql(text):
    result = subprocess.run(['docker', 'exec', '-i', DB, 'psql', '-XqAt', '-v', 'ON_ERROR_STOP=1',
                             '-U', 'postgres', '-d', 'campus_live'], input=text.encode(), capture_output=True)
    if result.returncode:
        raise RuntimeError('隔离 SQL 失败，检查结构与空库前提')
    return result.stdout.decode().strip()


def seed():
    if sql('SELECT count(*) FROM users') != '0':
        raise RuntimeError('仅允许空库')
    sql('\\set size 10000\n' + Path('scripts/capacity/seed.sql').read_text(encoding='utf8'))
    sql('''BEGIN;
    UPDATE activities SET mode='form',locked=true,signup_start=now()-interval '1 day',signup_end=starts_at,
      questions='[{"label":"QA","kind":"text","options":[],"required":true}]' WHERE id=1;
    INSERT INTO activity_registrations(activity_id,user_id,nickname,answers,submitted_at)
      SELECT 1,id,nickname,'[["=1+1"]]',now() FROM users WHERE id<=10000;
    INSERT INTO comments(team_id,author_id,body) SELECT team_id,2,'合成讨论' FROM recruitments LIMIT 1;
    INSERT INTO reports(team_id,revision,reporter_id,explanation) SELECT team_id,1,2,'合成反馈' FROM recruitments LIMIT 1;
    INSERT INTO audit_events(request_id,actor_id,action,resource_type,resource_id,reason_code)
      VALUES(gen_random_uuid(),1,'qa.check','activity',1,'TEST');
    COMMIT; ANALYZE;''')


async def main():
    if sys.flags.optimize or os.getenv('CA_PROJECT') != 'ca11lab' or os.getenv('DOCKER_HOST'):
        raise RuntimeError('需要本机 ca11lab 和启用断言的 Python')
    context = subprocess.check_output(['docker','context','inspect','--format','{{.Endpoints.docker.Host}}'],text=True)
    if not context.startswith(('unix://','npipe://')):
        raise RuntimeError('仅可使用本地 Docker')
    if 'SITE_HOST=campus.test' not in Path('.env.production').read_text().splitlines():
        raise RuntimeError('仅可使用临时测试配置')
    if sys.argv[1:] == ['seed']:
        return seed()
    assert sql("SELECT count(*) FROM users WHERE password_hash='$argon2id$synthetic'") in ('10002','10000')
    assert sql("SELECT has_table_privilege('ca_app','audit_events','UPDATE') OR has_table_privilege('ca_app','_sqlx_migrations','INSERT') OR has_schema_privilege('ca_app','public','CREATE')") == 'f'
    password = secrets.token_hex(20)
    hashed = PasswordHasher(time_cost=2,memory_cost=19456,parallelism=1).hash(password)
    sql(f"UPDATE users SET password_hash='{hashed}' WHERE id IN (1,2)")
    activity = sql('SELECT public_id FROM activities WHERE id=1')
    # The capacity fixture uses .invalid, deliberately rejected by the visit endpoint.
    tool = sql("UPDATE tools SET url='https://tools.example.org/qa',url_key='tools.example.org/qa' WHERE id=(SELECT id FROM tools ORDER BY id LIMIT 1) RETURNING id")
    start = time.perf_counter
    async with aiohttp.ClientSession(headers={'Host':'campus.test','Origin':ORIGIN}, cookie_jar=aiohttp.DummyCookieJar(),timeout=aiohttp.ClientTimeout(total=125)) as client:
        async def request(path, code=200, user=None, method='GET', **kwargs):
            headers = {'Cookie':user} if user else {}
            headers.update(kwargs.pop('headers',{}))
            async with client.request(method, BASE+path, headers=headers, allow_redirects=False,
                                      ssl=SSL, server_hostname='campus.test', **kwargs) as r:
                assert r.status == code, (path, r.status)
                if path.startswith('/api/'):
                    assert 'no-store' in r.headers['Cache-Control']
                return await r.read(), r.headers
        async def login(n):
            _, h = await request('/api/v1/auth/login',204,method='POST',json={'email':str(9800000000+n)+'@qq.com','password':password})
            cookie = h['Set-Cookie']
            assert all(k in cookie for k in ('__Host-ca_session=', 'Secure', 'HttpOnly', 'SameSite=Lax', 'Path=/'))
            user = cookie.split(';')[0]
            data = json.loads((await request('/api/v1/me',user=user))[0])['data']
            return user, data['csrf_token']
        admin, csrf = await login(1)
        member, token = await login(2)
        await request('/api/v1/admin/reports',403,member)
        await request('/api/v1/auth/logout',403,member,'POST',headers={'Origin':'https://other.invalid'})
        url = '/api/v1/admin/activities/'+activity+'/export'
        await request(url,403,admin,'POST')
        await request(url,403,member,'POST',headers={'X-CSRF-Token':token})
        t = start()
        csv, h = await request(url,user=admin,method='POST',headers={'X-CSRF-Token':csrf})
        assert len(csv.splitlines()) == 10001 and b"'=1+1" in csv
        print('csv_ms',round((start()-t)*1000,2),len(csv),flush=True)
        visit = '/api/v1/tools/'+tool+'/visit?version='
        assert (await request(visit+'1',303))[1]['Location'].startswith('https://tools.example.org/')
        assert 'Location' not in (await request(visit+'2',404))[1]
        assert (await request('/admin/reports'))[0] == (await request('/'))[0]
        async def connect():
            ws = await client.ws_connect(BASE+'/api/v1/ws',headers={'Cookie':member},protocols=('campus.v1',),ssl=SSL,server_hostname='campus.test',autoping=False)
            assert (await ws.receive_json(timeout=5))['type'] == 'hello'
            await ws.send_json({'type':'auth','request_id':'lab','csrf_token':token})
            assert (await ws.receive_json(timeout=5))['type'] == 'ready'
            return ws
        async with await connect() as ws:
            for name in ('club','teams','tag','miss','unread','cases'):
                samples = []
                for _ in range(20):
                    t = start()
                    result = (await request('/api/v1'+READS[name],user=member if name=='unread' else admin))[0]
                    samples.append((start()-t)*1000)
                    assert check(name,json.loads(result)['data'],10000), name
                    await asyncio.sleep(.055)
                print(name,distribution(samples),flush=True)
            ping = await ws.receive(timeout=32)
            assert ping.type == aiohttp.WSMsgType.PING
            await ws.pong(ping.data)
        async with await connect():
            print('WSS ready + ping/pong + reconnect OK')
    print('bytes',sql('SELECT pg_database_size(current_database())'))


if __name__ == '__main__':
    asyncio.run(main())
