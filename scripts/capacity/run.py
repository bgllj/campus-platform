"""Run from the repository root. No external sites, credentials or datasets."""

import argparse
import asyncio
import csv
import gzip
import hashlib
import json
import math
import os
import platform
import statistics
import subprocess
import threading
import time
from datetime import datetime, timezone
from pathlib import Path

import aiohttp
import psutil
from lab import BINARY, ROOT, Lab

CLOCK = time.perf_counter
HOME = ("club", "events", "latest", "featured")
READS = {
    "club": "/club",
    "events": "/activities",
    "latest": "/teams?page_size=3",
    "featured": "/tools?featured=true&page_size=3",
    "teams": "/teams?q=qt&category=project",
    "tag": "/tools?q=接口测试",
    "miss": "/tools?q=不存在的词",
    "deep": "/tools?page=70",
    "cases": "/admin/reports",
    "unread": "/rooms",
}


def check(name, data, size):
    if name == "club":
        return bool(data["intro"])
    if name == "events":
        return bool(data["items"])
    if name == "unread":
        return data["rooms"][0]["unread"] == size
    if name == "miss":
        return data == []
    if len(data) != (3 if name in HOME else 12):
        return False
    if name in ("latest", "teams"):
        return all(
            t["state"] == "open"
            and t["vacancies"] > 0
            and (
                name == "latest" or (t["category"] == "project" and t["skills"] == "Qt")
            )
            for t in data
        )
    if name == "tag":
        return all("接口测试" in t["tags"] for t in data)
    if name == "featured":
        return [t["featured_rank"] for t in data] == [1, 2, 3]
    if name == "cases":
        return all(t["topic"] == "other" and not t.get("explanation") for t in data)
    return (
        name == "deep"
        and len({t["id"] for t in data}) == 12
        and [t["name"] for t in data] == [f"开发助手{i}" for i in range(829, 841)]
    )


def distribution(values):
    v = sorted(values)
    return dict(
        n=len(v),
        mean=round(statistics.fmean(v), 3),
        p95=round(v[math.ceil(len(v) * 0.95) - 1], 3),
        p99=round(v[math.ceil(len(v) * 0.99) - 1], 3),
    )


class Samples:
    def __init__(self, path):
        self.path = path
        self.timing = []
        self.failed = False

    def consume(self, stream, forbidden):
        # Read the API pipe continuously. Never copy raw log text to a result file.
        for line in stream:
            if any(s in line for s in forbidden):
                self.failed = True
            try:
                fields = json.loads(line)["fields"]
                if "acquired_after_secs" in fields:
                    self.timing.append(
                        (CLOCK(), float(fields["acquired_after_secs"]) * 1000)
                    )
            except (ValueError, KeyError):
                self.failed = True

    async def phase(self, client, lab, size, users, seconds, label):
        start = CLOCK()
        stop = start + seconds
        counters = {}
        errors = []
        measurements = []
        system = []

        def emit(name, at, status):
            ms = (CLOCK() - at) * 1000
            counters.setdefault(name, []).append(ms)
            measurements.append((round(at - start, 6), name, round(ms, 3), status))
            if status != 200:
                errors.append(name)

        async def request(name):
            headers = {}
            if name in ("cases", "unread"):
                key = lab.sessions[int(name == "unread")]
                headers["Cookie"] = "__Host-ca_session=" + key
            at = CLOCK()
            status = 0
            try:
                async with client.get(
                    lab.url + READS[name], headers=headers, allow_redirects=False
                ) as res:
                    status = res.status
                    if status == 200:
                        doc = await res.json()
                        if res.headers.get("Cache-Control") != "no-store" or not check(
                            name, doc["data"], size
                        ):
                            status = -1
            except (
                aiohttp.ClientError,
                TimeoutError,
                ValueError,
                KeyError,
                IndexError,
                TypeError,
            ):
                status = -2
            emit(name, at, status)
            return status == 200

        async def worker(i):
            tasks = ["home", "teams", "tag", "miss", "deep", "cases", "unread"]
            while CLOCK() < stop and not errors and not self.failed:
                task = tasks[i % len(tasks)]
                if task == "home":
                    at = CLOCK()
                    ok = all(await asyncio.gather(*(request(key) for key in HOME)))
                    emit("home", at, 200 if ok else -1)
                else:
                    await request(task)
                i += 1

        done = asyncio.Event()

        async def monitor():
            previous = {}
            last = start
            while not done.is_set():
                tick = CLOCK()
                processes = [lab.pg, *lab.pg.children(), lab.process]
                times, rss = {}, [0, 0]
                for p in processes:
                    try:
                        a = p.cpu_times()
                        times[p.pid] = a.user + a.system
                        rss[int(p.pid == lab.process.pid)] += p.memory_info().rss
                    except psutil.NoSuchProcess:
                        pass
                # PG RSS sums include shared pages. Do not treat them as private memory.
                cpu = sum(v - previous.get(pid, v) for pid, v in times.items()) / max(
                    tick - last, 0.001
                )
                previous, last = times, tick
                db = await asyncio.to_thread(
                    lab.sql,
                    "SELECT count(*),count(*) FILTER(WHERE state='active'),"
                    "count(*) FILTER(WHERE wait_event_type='Lock') FROM pg_stat_activity"
                    " WHERE datname=current_database() AND pid<>pg_backend_pid();",
                )
                sample = [
                    round(tick - start, 3),
                    round(cpu, 3) if system else None,
                    *[round(x / 1048576, 2) for x in rss],
                    psutil.virtual_memory().available // 1048576,
                    *map(int, db.split("|")),
                ]
                system.append(sample)
                if rss[1] > 512 * 1048576 or sample[4] < 512:
                    errors.append("memory")
                    return
                try:
                    await asyncio.wait_for(done.wait(), max(0.05, 1 - (CLOCK() - tick)))
                except TimeoutError:
                    pass

        sampler = asyncio.create_task(monitor())
        try:
            await asyncio.gather(*(worker(i) for i in range(users)))
        finally:
            end = CLOCK()
            done.set()
            await sampler
        pool = [
            (round(t - start, 6), round(ms, 3))
            for t, ms in self.timing
            if start <= t <= end
        ]
        self.timing.clear()
        if label.endswith("sample") and any(name not in counters for name in READS):
            errors.append("incomplete")
        elapsed = end - start
        http = [v for k, values in counters.items() if k != "home" for v in values]
        tasks = [v for k, values in counters.items() if k not in HOME for v in values]
        stats = {k: distribution(v) for k, v in counters.items()}
        for k, v in [("http", http), ("tasks", tasks)]:
            if v:
                stats[k] = dict(**distribution(v), rate=round(len(v) / elapsed, 2))
        if pool:
            stats["acquire"] = distribution([v[1] for v in pool])
        with gzip.open(self.path / (label + ".csv.gz"), "wt") as f:
            out = csv.writer(f)
            out.writerow(["elapsed_s", "operation", "ms", "status"])
            out.writerows(measurements)
            out.writerows((t, "acquire", ms, "") for t, ms in pool)
        with (self.path / (label + ".resources.csv")).open("w") as f:
            out = csv.writer(f)
            out.writerow(
                [
                    "elapsed_s",
                    "api_pg_cpu_cores",
                    "pg_rss_sum_mib",
                    "api_rss_mib",
                    "host_available_mib",
                    "connections",
                    "active",
                    "waiting_lock",
                ]
            )
            out.writerows(system)
        result = dict(
            label=label,
            elapsed_s=round(elapsed, 3),
            stats_ms=stats,
            errors=len(errors),
            failed_checks=sorted(set(errors)),
            http_error_pct=round(
                100 * sum(1 for n in errors if n in READS) / max(len(http), 1), 4
            ),
            max_cpu=max((r[1] or 0 for r in system), default=0),
            max_api_mib=max(r[3] for r in system),
            max_pg_rss_sum_mib=max(r[2] for r in system),
            peak_connections=max(r[5] for r in system),
            peak_active=max(r[6] for r in system),
        )
        (self.path / (label + ".json")).write_text(json.dumps(result, indent=2) + "\n")
        print(label, stats.get("http"), errors[:2], flush=True)
        if errors or self.failed or not http:
            raise RuntimeError("failed assertion, resource guard or unsafe logs")


async def run(args):
    if os.environ.get("DATABASE_URL"):
        raise SystemExit("Unset DATABASE_URL")
    for values in [args.users, args.sizes, args.pools]:
        if len(values) != len(set(values)):
            raise SystemExit("duplicate parameters would overwrite measurements")
    target = args.output.resolve()
    if target.is_relative_to(ROOT):
        raise SystemExit("Keep raw results outside the repository")
    target.mkdir(mode=0o700, parents=True, exist_ok=False)
    meta = dict(
        start=datetime.now(timezone.utc).isoformat(),
        kernel=platform.release(),
        commit=subprocess.check_output(
            ["git", "rev-parse", "HEAD"], cwd=ROOT, text=True
        ).strip(),
        binary=hashlib.sha256(BINARY.read_bytes()).hexdigest(),
        time_unit="ms",
        seed="ordinal-v1",
        params=vars(args),
        api_address_space_mib=768,
        cpu_max=Path("/sys/fs/cgroup/cpu.max").read_text().strip(),
        memory_max=Path("/sys/fs/cgroup/memory.max").read_text().strip(),
    )
    for size in args.sizes:
        lab = Lab()
        try:
            lab.setup(size)
            meta.update(
                image=lab.image,
                pg=lab.sql("show server_version;show shared_buffers;show work_mem;"),
            )
            (target / "environment.json").write_text(
                json.dumps(meta, default=str, indent=2) + "\n"
            )
            for pool in args.pools:
                monitor = Samples(target)
                with lab.api(pool) as proc:
                    t = threading.Thread(
                        target=monitor.consume,
                        args=(
                            proc.stderr,
                            [
                                *lab.sessions,
                                "@qq.com",
                                "组内讨论示例",
                                "排版问题",
                                lab.env["DATABASE_URL"],
                            ],
                        ),
                    )
                    t.start()
                    async with aiohttp.ClientSession(
                        timeout=aiohttp.ClientTimeout(total=6)
                    ) as client:
                        async with client.get(lab.url + "/health/ready") as reply:
                            if reply.status != 200:
                                raise RuntimeError("readiness failed")
                        for n in args.users:
                            for repeat in range(args.repeats):
                                key = f"n{size}-p{pool}-u{n}-r{repeat + 1}"
                                for name, seconds in [
                                    ("warm", args.warm),
                                    ("sample", args.seconds),
                                ]:
                                    await monitor.phase(
                                        client, lab, size, n, seconds, key + "-" + name
                                    )
                                async with client.get(
                                    lab.url + "/health/ready"
                                ) as reply:
                                    if reply.status != 200:
                                        raise RuntimeError("post-load readiness failed")
                t.join()
                if monitor.failed:
                    raise RuntimeError("check sanitized log fields")
        finally:
            lab.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("output", type=Path)
    parser.add_argument(
        "--sizes", nargs="+", type=int, choices=[1000, 10000], default=[1000, 10000]
    )
    parser.add_argument("--pools", nargs="+", type=int, choices=[3, 5, 8], default=[5])
    parser.add_argument(
        "--users", nargs="+", type=int, choices=[1, 5, 10], default=[1, 5, 10]
    )
    parser.add_argument(
        "--warm", type=int, choices=range(1, 61), default=3, metavar="1..60"
    )
    parser.add_argument(
        "--seconds", type=int, choices=range(3, 181), default=12, metavar="3..180"
    )
    parser.add_argument("--repeats", type=int, choices=[1, 2, 3], default=1)
    asyncio.run(run(parser.parse_args()))
