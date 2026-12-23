import hashlib
import json
import subprocess
import tempfile
import unittest
from pathlib import Path

import sys

sys.path.insert(0, str(Path(__file__).parents[1]))
import generate_release_manifests as manifests
import pytest


class ReleaseManifestTest(unittest.TestCase):
    def make_assets(self, directory: Path, version: str = "0.2.1") -> None:
        for platform in manifests.PLATFORMS:
            suffix = ".zip" if platform.startswith("windows") else ".tar.gz"
            (directory / f"smorg-{version}-{platform}{suffix}").write_bytes(f"{platform}\n".encode())

    def test_generates_hash_pinned_homebrew_and_scoop_manifests(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            assets = root / "assets"
            output = root / "output"
            assets.mkdir()
            self.make_assets(assets)
            manifests.generate_manifests("0.2.1", assets, output)
            formula = (output / "smorg.rb").read_text()
            scoop = json.loads((output / "smorg.json").read_text())
            inventory = json.loads((output / "smorg-assets.json").read_text())
            expected = hashlib.sha256((assets / "smorg-0.2.1-windows-x86_64.zip").read_bytes()).hexdigest()
            assert expected in scoop["architecture"]["64bit"]["hash"]
            assert inventory["version"] == "0.2.1"
            assert inventory["assets"]["windows-x86_64"]["sha256"] == expected
            assert set(inventory["assets"]) == set(manifests.PLATFORMS)
            assert 'bin "smorg"' in formula
            assert "smorg-0.2.1-linux-x86_64.tar.gz" in formula
            assert "macos-x86_64" not in formula
            assert formula.count("class Smorg < Formula") == 1
            assert formula.count("\nend\n") == 1
            assert formula.index('  bin "smorg"') < formula.rindex("\nend\n")

    def test_platforms_match_publish_workflow_release_binaries_matrix(self):
        root = Path(__file__).resolve().parents[2]
        completed = subprocess.run(
            [
                "ruby",
                "-ryaml",
                "-rjson",
                "-e",
                "puts JSON.generate(YAML.load_file(ARGV.fetch(0)))",
                str(root / ".github/workflows/publish.yml"),
            ],
            capture_output=True,
            text=True,
            check=True,
        )
        workflow = json.loads(completed.stdout)
        matrix = workflow["jobs"]["release-binaries"]["strategy"]["matrix"]["include"]
        assert set(manifests.PLATFORMS) == {entry["platform"] for entry in matrix}

    def test_missing_platform_asset_fails_closed(self):
        with tempfile.TemporaryDirectory() as root:
            assets = Path(root)
            self.make_assets(assets)
            (assets / "smorg-0.2.1-windows-arm64.zip").unlink()
            with pytest.raises(ValueError):
                manifests.collect_assets(assets, "0.2.1")


if __name__ == "__main__":
    unittest.main()
