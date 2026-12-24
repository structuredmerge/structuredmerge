"""Offline tests for the locked-crate gate: registry and advisory answers are injected."""
import contextlib
import importlib.util
import io
import json
import pathlib
import tempfile
import unittest
from unittest import mock

SCRIPT = pathlib.Path(__file__).resolve().parents[1] / "check_locked_crates.py"
spec = importlib.util.spec_from_file_location("check_locked_crates", SCRIPT)
gate = importlib.util.module_from_spec(spec)
spec.loader.exec_module(gate)

LOCK = """
version = 4

[[package]]
name = "demo"
version = "1.0.0"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "abc"

[[package]]
name = "local"
version = "0.1.0"
"""


class LockedCratesTest(unittest.TestCase):
    def run_gate(self, release=None, advisory=None):
        release = {"vers": "1.0.0", "cksum": "abc", "yanked": False} | (release or {})

        def fetch(url, payload=None):
            if url.startswith(gate.INDEX):
                self.assertTrue(url.endswith("/de/mo/demo"))
                return json.dumps(release)
            if url.endswith("/querybatch"):
                self.assertEqual(1, len(payload["queries"]))
                return json.dumps({"results": [{"vulns": [{"id": "X-1"}]} if advisory else {}]})
            return json.dumps(advisory)

        with tempfile.TemporaryDirectory() as directory, mock.patch.object(gate, "fetch", fetch):
            lockfile = pathlib.Path(directory, "Cargo.lock")
            lockfile.write_text(LOCK)
            out, err = io.StringIO(), io.StringIO()
            with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
                status = gate.main([str(lockfile)])
        return status, out.getvalue(), err.getvalue()

    def test_a_clean_lock_passes(self):
        self.assertEqual(0, self.run_gate()[0])

    def test_a_yanked_crate_fails(self):
        status, _, err = self.run_gate(release={"yanked": True})
        self.assertEqual(1, status)
        self.assertIn("demo 1.0.0 is yanked", err)

    def test_an_altered_checksum_fails(self):
        self.assertEqual(1, self.run_gate(release={"cksum": "other"})[0])

    def test_a_version_missing_from_the_index_fails(self):
        self.assertEqual(1, self.run_gate(release={"vers": "2.0.0"})[0])

    def test_a_vulnerable_crate_fails(self):
        status, _, err = self.run_gate(advisory={"summary": "bad", "affected": [{}]})
        self.assertEqual(1, status)
        self.assertIn("demo 1.0.0 has advisory X-1: bad", err)

    def test_an_unmaintained_crate_is_only_a_notice(self):
        advisory = {"summary": "gone", "affected": [{"database_specific": {"informational": "unmaintained"}}]}
        status, out, _ = self.run_gate(advisory=advisory)
        self.assertEqual(0, status)
        self.assertIn("notice: demo 1.0.0 has advisory X-1: gone", out)

    def test_a_failed_lookup_is_not_a_pass(self):
        with mock.patch.object(gate.urllib.request, "urlopen", side_effect=OSError("down")):
            with self.assertRaises(OSError):
                gate.fetch("https://example.invalid")


if __name__ == "__main__":
    unittest.main()
