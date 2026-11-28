import os
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import build_freshness as bf


class SourcesNewerThanTest(unittest.TestCase):
    def test_sources_newer_than_sees_crates_dir(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            binary = root / "mmdr"
            binary.write_text("bin")
            src = root / "crates" / "mmdr" / "src" / "main.rs"
            src.parent.mkdir(parents=True)
            src.write_text("fn main() {}\n")
            roots = [root / "src", root / "crates"]

            os.utime(binary, (1000, 1000))
            os.utime(src, (2000, 2000))
            self.assertTrue(bf.sources_newer_than(binary, roots))

            os.utime(binary, (3000, 3000))
            self.assertFalse(bf.sources_newer_than(binary, roots))

    def test_sees_newer_crate_manifest(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            binary = root / "mmdr"
            binary.write_text("bin")
            manifest = root / "crates" / "mmdr" / "Cargo.toml"
            manifest.parent.mkdir(parents=True)
            manifest.write_text("[package]\n")
            roots = [root / "src", root / "crates"]

            os.utime(binary, (1000, 1000))
            os.utime(manifest, (2000, 2000))
            self.assertTrue(bf.sources_newer_than(binary, roots))

            os.utime(binary, (3000, 3000))
            self.assertFalse(bf.sources_newer_than(binary, roots))

    def test_missing_roots_are_ignored(self):
        with tempfile.TemporaryDirectory() as d:
            binary = Path(d) / "mmdr"
            binary.write_text("bin")
            self.assertFalse(bf.sources_newer_than(binary, [Path(d) / "nope"]))


if __name__ == "__main__":
    unittest.main()
