"""Local release and disposable PostgreSQL. This harness never accepts a target URL."""

import hashlib
import os
import secrets
import socket
import subprocess as sp
from contextlib import contextmanager
from pathlib import Path
from urllib.parse import quote

import psutil

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
BINARY = ROOT / "backend/target/release/campus-api"
ORIGIN = "https://bench.invalid"


def docker(*args, **kwargs):
    return sp.check_output(["docker", *args], cwd=ROOT, text=True, **kwargs).strip()


class Lab:
    def __init__(self):
        self.name = "ca_bench_" + secrets.token_hex(16)
        self.created = False
        self.sessions = [secrets.token_hex(32) for _ in range(3)]
        self.process = None

    def sql(self, sql):
        return docker(
            "exec",
            "-i",
            self.container,
            "psql",
            "-XqAt",
            "-v",
            "ON_ERROR_STOP=1",
            "-U",
            "campus",
            "-d",
            self.name,
            input=sql,
        )

    def setup(self, size):
        if os.environ.get("DATABASE_URL"):
            raise RuntimeError("unset DATABASE_URL for local runs")
        conf = dict(
            line.split("=", 1)
            for line in (ROOT / ".env").read_text().splitlines()
            if "=" in line and not line.startswith("#")
        )
        if conf.get("DATABASE_URL"):
            raise RuntimeError("local .env must not target an external database")
        endpoint = docker(
            "context", "inspect", "--format", "{{.Endpoints.docker.Host}}"
        )
        if not endpoint.startswith("unix://"):
            raise RuntimeError("requires a local Docker engine")
        password = quote(conf["POSTGRES_PASSWORD"], safe="")
        self.container = docker("compose", "ps", "-q", "db")
        host, port = docker("port", self.container, "5432/tcp").split(":")
        if host != "127.0.0.1" or not port.isdigit() or not password:
            raise RuntimeError("use the local Compose database")
        self.pg = psutil.Process(
            int(docker("inspect", "-f", "{{.State.Pid}}", self.container))
        )
        self.image = docker("inspect", "-f", "{{.Image}}", self.container)
        docker("exec", self.container, "createdb", "-U", "campus", self.name)
        self.created = True
        self.sql(
            f"ALTER DATABASE {self.name} SET work_mem = '2MB';"
            f"ALTER DATABASE {self.name} CONNECTION LIMIT 20;"
        )
        self.env = dict(
            PATH=os.environ["PATH"],
            TOKIO_WORKER_THREADS="2",
            PUBLIC_ORIGIN=ORIGIN,
            AUTH_SECRET=secrets.token_hex(32),
            CHAT_EVIDENCE_KEY=secrets.token_hex(32),
            SMTP_HOST="mail.invalid",
            SMTP_USER="test",
            SMTP_FROM="test@example.invalid",
            SMTP_PASSWORD=secrets.token_hex(20),
            POOL_TIMING="1",
            DATABASE_URL=f"postgresql://campus:{password}@{host}:{port}/{self.name}",
        )
        sp.run([BINARY, "migrate"], env=self.env, check=True)
        self.sql(f"\\set size {size}\n" + (HERE / "seed.sql").read_text())
        self.sql(
            "INSERT INTO sessions(user_id,token_digest) VALUES "
            + ",".join(
                f"({i},decode('{hashlib.sha256(key.encode()).hexdigest()}','hex'))"
                for i, key in enumerate(self.sessions, 1)
            )
        )

    @contextmanager
    def api(self, pool):
        with socket.socket() as s:
            s.bind(("127.0.0.1", 0))
            addr = "127.0.0.1:" + str(s.getsockname()[1])
        self.url = "http://" + addr + "/api/v1"
        env = dict(self.env, DB_POOL_MAX=str(pool), API_BIND=addr)
        with sp.Popen(
            ["prlimit", "--as=805306368", "--", BINARY],
            env=env,
            stderr=sp.PIPE,
            text=True,
        ) as proc:
            try:
                self.process = psutil.Process(proc.pid)
                # Only the instance that reports successfully binding this address is used.
                if "API listening" not in proc.stderr.readline():
                    raise RuntimeError("release did not bind")
                yield proc
            finally:
                proc.terminate()
                try:
                    proc.wait(timeout=7)
                except sp.TimeoutExpired:
                    proc.kill()

    def close(self):
        if self.created:
            docker("exec", self.container, "dropdb", "-U", "campus", self.name)
            self.created = False
