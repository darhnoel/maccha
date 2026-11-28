"""Tests for scripts/bench_baseline.py (stdlib unittest)."""

import argparse
import contextlib
import io
import json
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import bench_baseline as bb  # noqa: E402


class CollectTest(unittest.TestCase):
    def test_collect_reads_mean_point_estimates(self):
        with tempfile.TemporaryDirectory() as d:
            p = Path(d, "render_svg", "flowchart_small", "m0")
            p.mkdir(parents=True)
            (p / "estimates.json").write_text(
                json.dumps({"mean": {"point_estimate": 1234.5}})
            )
            self.assertEqual(
                bb.collect(Path(d), "m0"), {"render_svg/flowchart_small": 1234.5}
            )


class ClearBaselineTest(unittest.TestCase):
    def test_stale_baseline_dirs_are_cleared(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            stale = [
                root / "render_svg" / "flowchart_small" / "m0",
                root / "layout_edge_routing" / "dense" / "m0",
            ]
            keep = root / "render_svg" / "flowchart_small" / "other"
            for p in stale + [keep]:
                p.mkdir(parents=True)
                (p / "estimates.json").write_text("{}")
            bb.clear_baseline(root, "m0")
            self.assertFalse(any(p.exists() for p in stale))
            self.assertTrue(keep.exists())
            self.assertEqual(bb.collect(root, "m0"), {})


class ClearBaselineValidationTest(unittest.TestCase):
    def test_clear_baseline_rejects_path_like_names(self):
        with tempfile.TemporaryDirectory() as d:
            outer = Path(d)
            root = outer / "criterion"
            victim = root / "render_svg" / "m0"
            victim.mkdir(parents=True)
            (outer / "x").mkdir()
            for name in ["..", "../x", "a/b", ""]:
                with self.subTest(name=name):
                    with self.assertRaises(ValueError):
                        bb.clear_baseline(root, name)
            self.assertTrue(victim.exists())
            self.assertTrue((outer / "x").exists())
            self.assertTrue(root.exists())

    def test_clear_baseline_rejects_reserved_criterion_names(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            for name in ["base", "new", "change", "report"]:
                kept = root / "render_svg" / "a" / name
                kept.mkdir(parents=True)
                with self.subTest(name=name):
                    with self.assertRaises(ValueError):
                        bb.clear_baseline(root, name)
                    self.assertTrue(kept.exists())


class RecordTest(unittest.TestCase):
    def test_record_applies_filter(self):
        results = {"render_svg/a": 1.0, "layout_edge_routing/b": 2.0}
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            args = argparse.Namespace(name="t", filter=bb.FAST_GROUPS)
            with (
                mock.patch.object(bb, "ROOT", root),
                mock.patch.object(bb, "BASELINE_DIR", root / "baselines"),
                mock.patch.object(bb, "run_benches", return_value=results),
            ):
                with contextlib.redirect_stdout(io.StringIO()):
                    self.assertEqual(bb.record(args), 0)
            out = next((root / "baselines").glob("t-*.json"))
            self.assertEqual(json.loads(out.read_text())["benches"], {"render_svg/a": 1.0})


class CompareTest(unittest.TestCase):
    def test_compare_flags_regressions_over_tolerance(self):
        base = {"a": 100.0, "b": 100.0, "c": 100.0}
        cur = {"a": 109.0, "b": 111.0, "d": 5.0}
        self.assertEqual(bb.regressions(base, cur, 0.10), [("b", 100.0, 111.0)])

    def test_compare_reports_benches_missing_from_current_run(self):
        self.assertEqual(bb.missing({"a": 1.0, "c": 1.0}, {"a": 1.0}), ["c"])


class CommandTest(unittest.TestCase):
    def test_bench_command_enables_criterion_and_saves_baseline(self):
        command, env = bb.bench_command("m0", None)
        self.assertEqual(env.get("MMDR_RUN_CRITERION_BENCHES"), "1")
        self.assertEqual(command[command.index("--save-baseline") + 1], "m0")

    def test_bench_command_passes_filter_through(self):
        command, _ = bb.bench_command("m0", "render_svg")
        self.assertEqual(command[-1], "render_svg")

    def test_bench_command_uses_stable_measurement_settings(self):
        command, _ = bb.bench_command("m0", None)
        args = command[command.index("--") + 1 :]
        self.assertEqual(args[args.index("--sample-size") + 1], "30")
        self.assertEqual(args[args.index("--warm-up-time") + 1], "1")
        self.assertEqual(args[args.index("--measurement-time") + 1], "3")

    def test_default_filter_selects_fast_groups_only(self):
        import re

        pattern = re.compile(bb.FAST_GROUPS)
        self.assertTrue(pattern.search("end_to_end/pie_medium"))
        self.assertTrue(pattern.search("layout/flowchart_tiny"))
        self.assertFalse(pattern.search("layout_edge_routing/dense_80_320"))
        self.assertFalse(pattern.search("layout_edge_routing_grid_modes/grid/dense_40_80"))


if __name__ == "__main__":
    unittest.main()
