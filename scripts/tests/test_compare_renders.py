import sys, tempfile, unittest
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import compare_renders as cr

class CorpusTest(unittest.TestCase):
    def test_corpus_includes_i18n_fixtures(self):
        with tempfile.TemporaryDirectory() as d:
            for rel in ["tests/fixtures/a/x.mmd", "docs/comparison_sources/y.mmd",
                        "benches/fixtures/z.mmd", "tests/i18n/fixtures/km/flowchart.mmd",
                        "tests/fixtures/notes.txt"]:
                p = Path(d, rel); p.parent.mkdir(parents=True, exist_ok=True); p.write_text("x")
            self.assertEqual(cr.corpus(Path(d)), [
                "benches/fixtures/z.mmd", "docs/comparison_sources/y.mmd",
                "tests/fixtures/a/x.mmd", "tests/i18n/fixtures/km/flowchart.mmd"])

class DiffTest(unittest.TestCase):
    def test_differences_compare_stdout_stderr_and_exit_code(self):
        base = {"a": (0, b"<svg/>", b""), "b": (0, b"<svg/>", b""), "c": (1, b"", b"err")}
        head = {"a": (0, b"<svg/>", b""), "b": (0, b"<svg />", b""), "c": (1, b"", b"err2")}
        self.assertEqual(cr.differences(base, head), ["b", "c"])

    def test_differences_flags_fixture_missing_on_one_side(self):
        base = {"a": (0, b"<svg/>", b"")}
        head = {"a": (0, b"<svg/>", b""), "b": (0, b"<svg/>", b"")}
        self.assertEqual(cr.differences(base, head), ["b"])

class ExitCodeTest(unittest.TestCase):
    def test_exit_code_fails_on_empty_corpus(self):
        self.assertEqual(cr.exit_code(0, 0), 2)

    def test_exit_code_reports_differences(self):
        self.assertEqual(cr.exit_code(5, 1), 1)
        self.assertEqual(cr.exit_code(5, 0), 0)
