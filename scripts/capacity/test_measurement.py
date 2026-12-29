import io
import os
import unittest
from pathlib import Path
from unittest.mock import patch

from lab import Lab
from run import Samples, check, distribution


class Measurement(unittest.TestCase):
    def test_nearest_rank_without_interpolation(self):
        self.assertEqual(
            distribution(range(100, 0, -1)), dict(n=100, mean=50.5, p95=95, p99=99)
        )
        self.assertEqual(distribution([17])["p99"], 17)

    def test_reject_wrong_records_even_with_http_success(self):
        self.assertFalse(check("miss", [{}], 1000))
        self.assertFalse(check("unread", {"rooms": [{"unread": 999}]}, 1000))
        self.assertFalse(
            check("cases", [{"topic": "other", "explanation": "private"}] * 12, 1000)
        )
        rows = [dict(id=str(i), name=f"开发助手{i}") for i in range(829, 841)]
        self.assertTrue(check("deep", rows, 1000))
        self.assertFalse(check("deep", rows[::-1], 1000))

    def test_log_checks_keep_timing_only(self):
        samples = Samples(Path("."))
        samples.consume(
            io.StringIO('{"fields":{"acquired_after_secs":0.002}}\n'), ["marker"]
        )
        self.assertEqual(samples.timing[0][1], 2)
        self.assertFalse(samples.failed)
        samples.consume(io.StringIO('{"fields":{"message":"marker"}}'), ["marker"])
        self.assertTrue(samples.failed)
        self.assertNotIn("marker", repr(vars(samples)))

    @patch.dict(os.environ, {"DATABASE_URL": "postgresql://example.invalid/test"})
    @patch("lab.docker")
    def test_external_target_fails_before_database_creation(self, docker):
        lab = Lab()
        with self.assertRaises(RuntimeError):
            lab.setup(1000)
        lab.close()
        docker.assert_not_called()

    @patch("lab.docker")
    def test_cleanup_only_targets_a_database_we_created(self, docker):
        lab = Lab()
        lab.container = "dev"
        lab.close()
        docker.assert_not_called()
        lab.created = True
        lab.close()
        lab.close()
        self.assertRegex(lab.name, "^ca_bench_[a-f0-9]{32}$")
        docker.assert_called_once_with(
            "exec", "dev", "dropdb", "-U", "campus", lab.name
        )
