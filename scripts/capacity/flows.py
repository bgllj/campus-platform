"""Exercise two real WS clients, reconnect, read cursor and reviewed cases."""

import asyncio
import json
import sys
import threading
import uuid
from pathlib import Path

import aiohttp
from lab import ORIGIN, Lab
from run import CLOCK, Samples, distribution


def require(ok, message):
    if not ok:
        raise RuntimeError(message)


async def event(ws, kind):
    async with asyncio.timeout(6):
        while True:
            item = await ws.receive_json()
            require(item["type"] != "error", "unexpected WS rejection")
            if item["type"] == kind:
                return item


async def connected(client, lab, headers, csrf, room, after):
    ws = await client.ws_connect(
        lab.url + "/ws", origin=ORIGIN, protocols=["campus.v1"], headers=headers
    )
    await event(ws, "hello")
    await ws.send_json(dict(type="auth", request_id="auth", csrf_token=csrf))
    await event(ws, "ready")
    await ws.send_json(
        dict(
            type="room.subscribe", request_id="sub", room_id=room, after_seq=str(after)
        )
    )
    await event(ws, "ack")
    return ws


async def exercise(lab, client, seed):
    headers = [{"Cookie": "__Host-ca_session=" + key} for key in lab.sessions]

    async def request(actor, path, body=None, status=200):
        h = headers[actor].copy()
        if body:
            h.update({"Origin": ORIGIN, "X-CSRF-Token": csrf[actor]})
        async with client.request(
            "POST" if body else "GET",
            lab.url + path,
            headers=h,
            json=body,
            allow_redirects=False,
        ) as res:
            require(res.status == status, f"HTTP expected {status} got {res.status}")
            return (await res.json()).get("data")

    csrf = [(await request(i, "/me"))["csrf_token"] for i in range(3)]
    await request(1, "/admin/reports", status=403)
    # Both authors must receive the same stream, including the peer's messages.
    room = (await request(1, "/rooms"))["rooms"][0]["id"]
    expected = list(range(seed + 1, seed + 9))
    a, b = await asyncio.gather(
        *(connected(client, lab, headers[i], csrf[i], room, seed) for i in (1, 2))
    )
    durations = []
    try:
        for k in range(4):

            async def send(ws, k):
                start = CLOCK()
                await ws.send_json(
                    dict(
                        type="message.send",
                        room_id=room,
                        request_id=f"r{k}",
                        client_id=str(uuid.uuid4()),
                        data={"body": "组内讨论示例"},
                    )
                )
                return start

            starts = await asyncio.gather(send(a, k), send(b, k))

            async def receive(ws, start, k):
                ack = False
                seen = []
                async with asyncio.timeout(6):
                    while not ack or len(seen) < 2:
                        frame = await ws.receive_json()
                        require(frame["type"] != "error", "send rejected")
                        if frame["type"] == "ack":
                            require(frame["request_id"] == f"r{k}", "wrong request")
                            durations.append(round((CLOCK() - start) * 1000, 3))
                            ack = True
                        elif frame["type"] == "message.created":
                            seen.append(int(frame["seq"]))
                require(
                    seen == expected[2 * k : 2 * k + 2], "live ordering or duplication"
                )

            await asyncio.gather(receive(a, starts[0], k), receive(b, starts[1], k))
    finally:
        await a.close()
        await b.close()

    # Reconnect from the previous cursor. Pause a consumer, then read back each sequence.
    start = CLOCK()
    ws = await connected(client, lab, headers[1], csrf[1], room, seed)
    try:
        await asyncio.sleep(0.25)
        replay = [int((await event(ws, "message.created"))["seq"]) for _ in expected]
        require(replay == expected, "replay mismatch")
        replay_ms = round((CLOCK() - start) * 1000, 3)
        await ws.send_json(
            dict(
                type="room.read", room_id=room, request_id="read", seq=str(expected[-1])
            )
        )
        await event(ws, "ack")
        require(
            (await request(1, "/rooms"))["rooms"][0]["unread"] == 0,
            "unread did not clear",
        )
    finally:
        await ws.close()

    cases = await request(0, "/admin/reports")
    require(len(cases) == 12, "expected one page of cases")
    decisions = []
    for case in cases:
        before = CLOCK()
        path = "/admin/reports/" + case["id"]
        await request(
            0, path + "/assign", dict(action="claim", version=case["version"])
        )
        await request(
            0,
            path + "/resolution",
            dict(version=case["version"] + 1, action="resolve", reason="已修复界面"),
        )
        decisions.append(round((CLOCK() - before) * 1000, 3))
    checks = lab.sql("""SELECT count(*) FROM case_files WHERE resolved_at IS NOT NULL;
        SELECT count(*) FROM audit_events WHERE action IN ('case.assign','case.close');
        SELECT count(*) FROM chat_messages;""")
    require(checks.split() == ["12", "24", str(seed + 8)], "unexpected writes")
    return dict(
        seed=seed,
        ack_ms=durations,
        ack=distribution(durations),
        replay_count=len(replay),
        replay_including_pause_ms=replay_ms,
        pause_ms=250,
        claim_resolve_ms=decisions,
        decisions=distribution(decisions),
        audit_events=24,
    )


async def run(target):
    lab = Lab()
    result = []
    try:
        lab.setup(10000)
        monitor = Samples(target.parent)
        with lab.api(5) as proc:
            t = threading.Thread(
                target=monitor.consume,
                args=(
                    proc.stderr,
                    [
                        *lab.sessions,
                        "@qq.com",
                        "组内讨论示例",
                        "排版问题",
                        "已修复界面",
                    ],
                ),
            )
            t.start()
            async with aiohttp.ClientSession(
                timeout=aiohttp.ClientTimeout(total=8)
            ) as client:
                result = await exercise(lab, client, 10000)
        t.join()
        require(not monitor.failed, "sensitive data in logs")
        with target.open("x") as f:
            json.dump(result, f, indent=2)
        print("Two-party stream, replay, cursor, case and audit checks passed")
    finally:
        lab.close()


if __name__ == "__main__":
    asyncio.run(run(Path(sys.argv[1])))
