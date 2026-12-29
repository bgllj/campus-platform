"""Measure the built web app with a fresh browser context for every navigation."""

import subprocess
import sys
import threading
from pathlib import Path

from lab import HERE, Lab
from run import Samples


def measure(output):
    lab = Lab()
    try:
        lab.setup(1000)
        sink = Samples(output.parent)
        with lab.api(5) as proc:
            t = threading.Thread(
                target=sink.consume, args=(proc.stderr, [*lab.sessions, "@qq.com"])
            )
            t.start()
            port = lab.url.split(":")[2].split("/")[0]
            subprocess.run(
                ["node", HERE / "cold.mjs", port, output], check=True, timeout=180
            )
        t.join()
        if sink.failed:
            raise RuntimeError("unexpected log content")
    finally:
        lab.close()


if __name__ == "__main__":
    measure(Path(sys.argv[1]))
