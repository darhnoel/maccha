import contextlib
import io
import json
import subprocess
import sys
import tempfile
import time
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

    def test_jobs_default_is_one_per_core_and_overridable(self):
        with mock.patch.object(do.cr.os, "cpu_count", return_value=7):
            for cmd in ("check", "record"):
                extra = ["--baseline", "b.json"] if cmd == "check" else []
                self.assertEqual(do.worker_count(do.parse_args([cmd, *extra])), 7)
                self.assertEqual(do.worker_count(do.parse_args([cmd, *extra, "--jobs", "3"])), 3)

    def test_jobs_rejects_non_positive_and_non_integer(self):
        for bad in ("0", "-2", "x"):
            with self.assertRaises(SystemExit), contextlib.redirect_stderr(io.StringIO()):
                do.parse_args(["record", "--jobs", bad])

    def test_time_mode_is_serial(self):
        args = do.parse_args(["time"])
        self.assertEqual(args.cmd, "time")
        self.assertEqual(do.worker_count(args), 1)
        with mock.patch.object(do.cr.os, "cpu_count", return_value=16):
            self.assertEqual(do.worker_count(do.parse_args(["time"])), 1)
        with self.assertRaises(SystemExit), contextlib.redirect_stderr(io.StringIO()):
            do.parse_args(["time", "--jobs", "4"])

    def test_cmd_time_asserts_serial_workers(self):
        args = do.parse_args(["time"])
        with mock.patch.object(do, "worker_count", return_value=4):
            with self.assertRaises(AssertionError):
                do.cmd_time(args)

    def test_render_all_keeps_case_order_and_uses_own_paths(self):
        paths = []

        def fake(binary, name, cfg, out_svg):
            paths.append(out_svg)
            time.sleep(0.05 if name == do.CASES[0][0] else 0)  # the first case finishes last
            return {"sha256": name}

        with mock.patch.object(do, "render_case", side_effect=fake):
            out = do.render_all(Path("mmdr"), Path("svgs"), jobs=4)
        self.assertEqual(list(out), [name for name, _, _ in do.CASES])
        self.assertEqual(len(set(paths)), len(do.CASES))


if __name__ == "__main__":
    unittest.main()
