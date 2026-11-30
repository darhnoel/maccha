import io, sys, tempfile, unittest
from contextlib import redirect_stderr
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import mermaid_classes as mc


class ExtractTest(unittest.TestCase):
    def test_extract_lists_tag_and_class_pairs(self):
        self.assertEqual(
            mc.extract('<g class="node default"><rect class="basic"/></g>'),
            [("g", "node default"), ("rect", "basic")],
        )

    def test_extract_is_distinct_and_sorted_and_ignores_text(self):
        svg = '<rect x="1" class="b"/><rect class="b"/><g id="i" class="a"/><text> class="t"</text>'
        self.assertEqual(mc.extract(svg), [("g", "a"), ("rect", "b")])

    def test_lines_are_tab_separated(self):
        self.assertEqual(mc.lines("pie", '<path class="pieCircle"/>'), ["pie\tpath\tpieCircle"])


class MainTest(unittest.TestCase):
    def test_no_sources_exits_2(self):
        err = io.StringIO()
        with tempfile.TemporaryDirectory() as d, redirect_stderr(err):
            self.assertEqual(mc.main(["--mmdc", "mmdc", "--sources", d]), 2)
        self.assertIn("no *.mmd", err.getvalue())

    def test_missing_mmdc_exits_2(self):
        err = io.StringIO()
        with tempfile.TemporaryDirectory() as d, redirect_stderr(err):
            Path(d, "a.mmd").write_text("flowchart LR\nA-->B\n")
            self.assertEqual(mc.main(["--mmdc", str(Path(d, "no-such-mmdc")), "--sources", d]), 2)
        self.assertIn("error:", err.getvalue())


if __name__ == "__main__":
    unittest.main()
