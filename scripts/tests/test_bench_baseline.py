"""Tests for scripts/bench_baseline.py (stdlib unittest)."""

import json
import sys
import tempfile
import unittest
from pathlib import Path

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
