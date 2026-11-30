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
        with mock.patch.object(cr, "render_one", side_effect=lambda b, r, f, *_: (0, f.encode(), b"")):
            out = cr.render_all(Path("mmdr"), Path("."), files, jobs=3)
        self.assertEqual(list(out), files)
        self.assertEqual(out["b.mmd"], (0, b"b.mmd", b""))


class StripAndFormatTest(unittest.TestCase):
    WRAPPED = b'<svg><g id="mmdr-node-A" data-mmdr-kind="node"><rect/></g></svg>'

    def test_strip_results_strips_stdout_only(self):
        results = {"a": (0, self.WRAPPED, b"<g data-mmdr-kind=\"node\">warn")}
        out = cr.strip_results(results)
        self.assertEqual(out["a"], (0, b"<svg><rect/></svg>", b"<g data-mmdr-kind=\"node\">warn"))

    def test_stripped_head_equals_unwrapped_base(self):
        base = {"a": (0, b"<svg><rect/></svg>", b"")}
        head = {"a": (0, self.WRAPPED, b"")}
        self.assertEqual(cr.differences(base, head), ["a"])
        self.assertEqual(cr.differences(base, cr.strip_results(head)), [])

    def test_format_arg_defaults_to_svg_and_accepts_png(self):
        ap = cr.build_parser()
        self.assertEqual(ap.parse_args(["--base", "x"]).format, "svg")
        self.assertFalse(ap.parse_args(["--base", "x"]).strip_element_groups)
        args = ap.parse_args(["--base", "x", "--format", "png", "--strip-element-groups"])
        self.assertEqual((args.format, args.strip_element_groups), ("png", True))
        with self.assertRaises(SystemExit):
            ap.parse_args(["--base", "x", "--format", "pdf"])

    def test_png_with_strip_is_rejected(self):
        self.assertEqual(cr.main(["--base", "x", "--format", "png", "--strip-element-groups"]), 2)

    def test_render_one_png_reads_the_output_file(self):
        from unittest import mock
        def fake_run(cmd, cwd, capture_output):
            self.assertEqual(cmd[1:4], ["-i", "f.mmd", "-e"])
            self.assertEqual(cmd[4], "png")
            Path(cmd[cmd.index("-o") + 1]).write_bytes(b"\x89PNG-bytes")
            return mock.Mock(returncode=0, stdout=b"", stderr=b"err")
        with mock.patch.object(cr.subprocess, "run", side_effect=fake_run):
            self.assertEqual(cr.render_one(Path("mmdr"), Path("."), "f.mmd", "png"),
                             (0, b"\x89PNG-bytes", b"err"))

    def test_render_one_svg_is_unchanged(self):
        from unittest import mock
        run = mock.Mock(return_value=mock.Mock(returncode=0, stdout=b"<svg/>", stderr=b""))
        with mock.patch.object(cr.subprocess, "run", run):
            self.assertEqual(cr.render_one(Path("mmdr"), Path("."), "f.mmd"), (0, b"<svg/>", b""))
        self.assertEqual(run.call_args.args[0], ["mmdr", "-i", "f.mmd"])


class CssHooksTest(unittest.TestCase):
    def test_lost_class_token_is_a_difference(self):
        base = b'<path class="edgePath"/>'
        self.assertEqual(cr.lost_class_tokens(base, b'<path class="flowchart-link"/>'), ["edgePath"])
        self.assertEqual(cr.lost_class_tokens(base, b'<path class="edgePath flowchart-link"/>'), [])
        self.assertEqual(cr.lost_class_tokens(base + base, base), ["edgePath"])

    def test_lost_tokens_lists_only_fixtures_that_lost_one(self):
        base = {"a": (0, b'<g class="x"/>', b""), "b": (0, b'<g class="x"/>', b"")}
        head = {"a": (0, b'<g class="x y"/>', b""), "b": (0, b'<g class="y"/>', b"")}
        self.assertEqual(cr.lost_tokens(base, head), {"b": ["x"]})

    def test_added_classes_and_important_styles_strip_to_the_base(self):
        base = {"a": (0, b'<path class="edgePath" fill="#f96"/>', b"")}
        head = {"a": (0, b'<path class="edgePath flowchart-link" fill="#f96" style="fill:#f96 !important"/>', b"")}
        self.assertEqual(cr.differences(base, head), ["a"])
        self.assertEqual(
            cr.differences(cr.strip_css_hook_results(base), cr.strip_css_hook_results(head)), []
        )

    def test_strip_css_hooks_flag_and_png_rejection(self):
        ap = cr.build_parser()
        self.assertFalse(ap.parse_args(["--base", "x"]).strip_css_hooks)
        self.assertTrue(ap.parse_args(["--base", "x", "--strip-css-hooks"]).strip_css_hooks)
        self.assertEqual(cr.main(["--base", "x", "--format", "png", "--strip-css-hooks"]), 2)
