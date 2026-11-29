import os
import stat
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPTS = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(SCRIPTS))
import contact_sheet as cs  # noqa: E402

PNG_1X1 = bytes.fromhex(
    "89504e470d0a1a0a0000000d49484452000000010000000108060000001f15c489"
    "0000000d49444154789c6360f8ffff3f0005fe02fea7d3b4b60000000049454e44ae426082"
)

FAKE_MMDR = """#!/usr/bin/env python3
import sys
args = sys.argv[1:]
src = args[args.index("-i") + 1]
out = args[args.index("-o") + 1]
assert args[args.index("-e") + 1] == "png"
if "fail" in src:
    sys.stderr.write("boom\\n")
    sys.exit(1)
open(out, "wb").write(bytes.fromhex("%s"))
""" % PNG_1X1.hex()


def make_fake(directory: Path) -> Path:
    path = directory / "fake-mmdr"
    path.write_text(FAKE_MMDR)
    path.chmod(path.stat().st_mode | stat.S_IXUSR)
    return path


def make_fixtures(root: Path, lang: str, stems: list[str]) -> None:
    d = root / "tests" / "i18n" / "fixtures" / lang
    d.mkdir(parents=True)
    for stem in stems:
        (d / f"{stem}.mmd").write_text(f"flowchart LR\n  A[\"<{stem}> & ក\"]\n", encoding="utf-8")


class ContactSheetTest(unittest.TestCase):
    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.tmp = Path(self._tmp.name)
        self.addCleanup(self._tmp.cleanup)
        self.root = self.tmp / "repo"
        self.out = self.tmp / "out"

    def test_index_lists_every_fixture_sorted(self):
        make_fixtures(self.root, "km", ["pie", "class", "flowchart"])
        fake = make_fake(self.tmp)
        code = cs.main(["--lang", "km", "--mmdr", str(fake), "--out", str(self.out)], root=self.root)
        self.assertEqual(code, 0)
        html = (self.out / "index.html").read_text(encoding="utf-8")
        self.assertIn('lang="km"', html)
        self.assertIn('charset="utf-8"', html.lower())
        order = [html.index(f'src="{stem}.png"') for stem in ["class", "flowchart", "pie"]]
        self.assertEqual(order, sorted(order))
        self.assertEqual(html.count("<pre>"), 3)
        # fixture source is escaped
        self.assertIn("&lt;class&gt; &amp; ក", html)
        self.assertNotIn("<class>", html)
        for stem in ["class", "flowchart", "pie"]:
            self.assertTrue((self.out / f"{stem}.png").is_file())

    def test_missing_binary_exits_2(self):
        make_fixtures(self.root, "km", ["flowchart"])
        code = cs.main(
            ["--lang", "km", "--mmdr", str(self.tmp / "nope"), "--out", str(self.out)],
            root=self.root,
        )
        self.assertEqual(code, 2)

    def test_render_failure_exits_2_and_names_fixture(self):
        make_fixtures(self.root, "km", ["fail", "ok"])
        fake = make_fake(self.tmp)
        err = self.tmp / "stderr.txt"
        with open(err, "w") as sink:
            old, sys.stderr = sys.stderr, sink
            try:
                code = cs.main(
                    ["--lang", "km", "--mmdr", str(fake), "--out", str(self.out)], root=self.root
                )
            finally:
                sys.stderr = old
        self.assertEqual(code, 2)
        self.assertIn("fail.mmd", err.read_text())

    def test_unknown_language_exits_2(self):
        make_fixtures(self.root, "km", ["flowchart"])
        fake = make_fake(self.tmp)
        code = cs.main(["--lang", "xx", "--mmdr", str(fake), "--out", str(self.out)], root=self.root)
        self.assertEqual(code, 2)


if __name__ == "__main__":
    unittest.main()
