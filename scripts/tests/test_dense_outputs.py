import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import dense_outputs as do


class DenseOutputsTest(unittest.TestCase):
    def test_dense_source_edge_counts(self):
        for (n, e), edges in {(40, 80): 119, (60, 180): 239, (80, 320): 399}.items():
            self.assertEqual(do.dense_flowchart_source(n, e).count(" --> "), edges)

    def test_dense_source_head_and_tail(self):
        src = do.dense_flowchart_source(80, 320)
        self.assertTrue(src.startswith("flowchart LR\n  N0[Node 0]\n") and src.endswith("  N4 --> N19\n"))
        self.assertTrue(do.dense_flowchart_source(60, 180).endswith("  N3 --> N13\n"))
        self.assertTrue(do.dense_flowchart_source(40, 80).endswith("  N2 --> N8\n"))

    def test_heuristic_cases_disable_grid_router(self):
        cfgs = {name: cfg for name, _, cfg in do.CASES if name.endswith("_heuristic")}
        self.assertEqual(len(cfgs), 3)
        for cfg in cfgs.values():
            self.assertEqual(json.loads(cfg), {"flowchart": {"routing": {"enableGridRouter": False}}})

    def test_cases_cover_dense_and_perf_fixtures(self):
        names = [name for name, _, _ in do.CASES]
        self.assertEqual(
            names,
            [
                "dense_40_80",
                "dense_60_180",
                "dense_80_320",
                "dense_40_80_heuristic",
                "dense_60_180_heuristic",
                "dense_80_320_heuristic",
                "perf_ascii_40",
                "perf_km_40",
            ],
        )

    def test_check_refuses_other_machine(self):
        self.assertFalse(do.baseline_matches({"machine": "arm64", "system": "Darwin"}, "x86_64", "Linux"))
        self.assertTrue(do.baseline_matches({"machine": "arm64", "system": "Darwin"}, "arm64", "Darwin"))

    def test_differences_lists_changed_and_missing_cases(self):
        self.assertEqual(do.differences({"a": "1", "b": "2"}, {"a": "1", "b": "3", "c": "4"}), ["b", "c"])

    def test_median(self):
        self.assertEqual(do.median([3, 1, 2]), 2)
        self.assertEqual(do.median([4, 1, 2, 3]), 2.5)

    def test_render_case_never_reuses_a_stale_svg(self):
        timing = '{"total_us": 1, "layout_stage_us": {}}\n'
        ok = subprocess.CompletedProcess([], 0, stdout="", stderr=timing)
        with tempfile.TemporaryDirectory() as d:
            out_svg = Path(d) / "case.svg"
            out_svg.write_text("<svg>stale</svg>", encoding="utf-8")
            # mmdr "succeeds" but writes nothing: the old file must not be hashed.
            with mock.patch.object(do.subprocess, "run", return_value=ok):
                with self.assertRaises(FileNotFoundError):
                    do.render_case(Path("mmdr"), "dense_40_80", None, out_svg)
            self.assertFalse(out_svg.exists())


if __name__ == "__main__":
    unittest.main()
