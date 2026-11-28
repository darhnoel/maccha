"""Tests for scripts/font_fingerprint.py (stdlib unittest)."""

import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import font_fingerprint as ff  # noqa: E402


class FingerprintTest(unittest.TestCase):
    def test_in_place_font_upgrade_changes_fingerprint(self):
        with tempfile.TemporaryDirectory() as d:
            font = Path(d, "DejaVuSans.ttf")
            font.write_bytes(b"version 2.37")
            before = ff.fingerprint([str(font)])
            font.write_bytes(b"version 2.38")  # same family, style and path
            self.assertNotEqual(before, ff.fingerprint([str(font)]))

    def test_listing_is_sorted_deduplicated_and_names_each_file(self):
        with tempfile.TemporaryDirectory() as d:
            a, b = Path(d, "a.ttf"), Path(d, "b.otf")
            a.write_bytes(b"a")
            b.write_bytes(b"b")
            listing = ff.fingerprint([str(b), str(a), str(b)])
            lines = listing.splitlines()
            self.assertEqual(len(lines), 2)
            self.assertTrue(lines[0].endswith(str(a)))
            self.assertTrue(lines[1].endswith(str(b)))
            self.assertEqual(listing, ff.fingerprint([str(a), str(b)]))


if __name__ == "__main__":
    unittest.main()
