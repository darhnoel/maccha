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


class ParallelTest(unittest.TestCase):
    def test_parse_jobs(self):
        import argparse
        self.assertEqual(cr.parse_jobs("4"), 4)
        for bad in ("0", "-1", "x"):
            with self.assertRaises(argparse.ArgumentTypeError):
                cr.parse_jobs(bad)

    def test_jobs_default_is_one_per_core(self):
        from unittest import mock
        with mock.patch.object(cr.os, "cpu_count", return_value=6):
            self.assertEqual(cr.resolve_jobs(None), 6)
        self.assertEqual(cr.resolve_jobs(2), 2)

    def test_parallel_map_keeps_input_order(self):
        import time
        def slow_first(x):
            time.sleep(0.05 if x == 0 else 0)
            return x * 2
        self.assertEqual(cr.parallel_map(slow_first, range(8), 4), [x * 2 for x in range(8)])

    def test_render_all_keeps_sorted_file_order(self):
        from unittest import mock
        files = ["a.mmd", "b.mmd", "c.mmd"]
        with mock.patch.object(cr, "render_one", side_effect=lambda b, r, f: (0, f.encode(), b"")):
            out = cr.render_all(Path("mmdr"), Path("."), files, jobs=3)
        self.assertEqual(list(out), files)
        self.assertEqual(out["b.mmd"], (0, b"b.mmd", b""))
