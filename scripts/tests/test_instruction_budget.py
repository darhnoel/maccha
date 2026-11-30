import io
import sys
import tempfile
import unittest
from contextlib import redirect_stderr
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import instruction_budget as ib

ASCII = "tests/perf/flowchart_ascii_40.mmd"
KM = "tests/perf/flowchart_km_40.mmd"
OTHERS = [
    "benches/fixtures/flowchart_medium.mmd",
    "benches/fixtures/sequence_medium.mmd",
    "benches/fixtures/class_medium.mmd",
]


def counts(ascii_ir, other_ir=1000.0):
    return {ASCII: ascii_ir, **{f: other_ir for f in OTHERS}}


def cold(ascii_ir, km_ir):
    return {ASCII: ascii_ir, KM: km_ir}


class ParseIrTest(unittest.TestCase):
    def test_parse_ir_reads_comma_separated_total(self):
        out = "==1== I   refs:      1,234,567,890\n==1== done\n"
        self.assertEqual(ib.parse_ir(out), 1_234_567_890)

    def test_parse_ir_rejects_output_without_total(self):
        with self.assertRaises(ValueError):
            ib.parse_ir("==1== nothing here")


class PerRenderTest(unittest.TestCase):
    def test_per_render_subtracts_startup(self):
        # 1 render = startup + r; 11 renders = startup + 11 r.
        self.assertEqual(ib.per_render(5_000 + 100, 5_000 + 1_100), 100.0)


class ColdRenderTest(unittest.TestCase):
    def test_cold_render_subtracts_startup_only(self):
        self.assertEqual(ib.cold_render(5_000, 5_700), 700.0)


class GateTest(unittest.TestCase):
    def test_gate_passes_within_slack(self):
        self.assertEqual(
            ib.gate(counts(1000.0), counts(1100.0), cold(1000.0, 2000.0), 0.10, 3.0), []
        )

    def test_gate_fails_ascii_regression_over_slack(self):
        failures = ib.gate(counts(1000.0), counts(1101.0), cold(1000.0, 2000.0), 0.10, 3.0)
        self.assertEqual(len(failures), 1)
        self.assertIn(ASCII, failures[0])

    def test_gate_checks_every_ascii_fixture(self):
        head = counts(1000.0)
        head[OTHERS[1]] = 1200.0
        failures = ib.gate(counts(1000.0), head, cold(1000.0, 2000.0), 0.10, 3.0)
        self.assertEqual(len(failures), 1)
        self.assertIn(OTHERS[1], failures[0])

    def test_gate_fails_khmer_cold_ratio(self):
        failures = ib.gate(counts(1000.0), counts(1000.0), cold(1000.0, 3001.0), 0.10, 3.0)
        self.assertEqual(len(failures), 1)
        self.assertIn("km", failures[0])
        self.assertIn("cold", failures[0])

    def test_gate_khmer_cold_ratio_boundary_passes(self):
        self.assertEqual(
            ib.gate(counts(1000.0), counts(1000.0), cold(1000.0, 3000.0), 0.10, 3.0), []
        )

    def test_khmer_ratio_ignores_steady_state(self):
        # A cheap warm render must not hide an expensive cold one: the ratio
        # gate only looks at the cold counts.
        self.assertEqual(
            len(ib.gate_cold_ratio(cold(1000.0, 9000.0), 3.0)), 1
        )
        self.assertEqual(ib.gate_steady(counts(1000.0), counts(1000.0), 0.10), [])

    def test_ascii_cold_start_is_not_gated(self):
        # gate() takes no base cold counts, so ASCII cold drift cannot fail it.
        self.assertEqual(
            ib.gate(counts(1000.0), counts(1000.0), cold(10**9, 3 * 10**9), 0.10, 3.0), []
        )

    def test_table_reports_cold_rows(self):
        out = ib.table(
            counts(1000.0), counts(1050.0), cold(2000.0, 0.0) | {KM: 0.0},
            cold(2200.0, 4400.0), 0.10, 3.0,
        )
        self.assertIn("[cold, info only]", out)
        self.assertIn("2.000 x ascii", out)


class ProfileTest(unittest.TestCase):
    def test_profile_defaults_to_release_fast(self):
        self.assertEqual(ib.parse_args(["--base", "m0"]).profile, "release-fast")

    def test_profile_accepts_release(self):
        self.assertEqual(ib.parse_args(["--base", "m0", "--profile", "release"]).profile, "release")

    def test_profile_rejects_unknown(self):
        with redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
            ib.parse_args(["--base", "m0", "--profile", "dev"])

    def test_probe_path_follows_profile(self):
        t = Path("/t")
        self.assertEqual(ib.probe_path(t, "release-fast"), t / "release-fast/examples/perf_probe")
        self.assertEqual(ib.probe_path(t, "release"), t / "release/examples/perf_probe")

    def test_build_probe_passes_profile_and_returns_matching_path(self):
        with tempfile.TemporaryDirectory() as d, mock.patch.object(
            ib.cr, "cargo_build"
        ) as build, mock.patch.object(ib, "PROBE_SRC", Path(__file__)):
            tree, target = Path(d), Path(d) / "target"
            (tree / "Cargo.toml").write_text('[package]\nname = "maccha"\n')
            path = ib.build_probe(tree, target, "release")
        self.assertEqual(build.call_args.kwargs, {"profile": "release"})
        self.assertEqual(path, target / "release/examples/perf_probe")

    def test_build_probe_uses_the_trees_package_name(self):
        # The base ref (m0) predates the rename: its package is `mermaidrs`.
        seen = {}

        def fake_build(tree, target, *args, profile):
            seen["args"] = args
            seen["probe"] = (tree / "examples" / "perf_probe.rs").read_text()

        with tempfile.TemporaryDirectory() as d, mock.patch.object(
            ib.cr, "cargo_build", side_effect=fake_build
        ):
            tree, target = Path(d), Path(d) / "target"
            (tree / "Cargo.toml").write_text(
                '[workspace]\nmembers = ["crates/mmdr"]\n\n[package]\nname = "mermaidrs"\n'
            )
            ib.build_probe(tree, target, "release")
        self.assertEqual(seen["args"][:2], ("-p", "mermaidrs"))
        self.assertIn("mermaidrs::render(", seen["probe"])
        self.assertNotIn("maccha::", seen["probe"])

    def test_table_header_names_profile(self):
        out = ib.table(
            counts(1000.0), counts(1050.0), cold(2000.0, 0.0) | {KM: 0.0},
            cold(2200.0, 4400.0), 0.10, 3.0, "release",
        )
        self.assertIn("profile release", out.splitlines()[0])


class MainTest(unittest.TestCase):
    def test_missing_valgrind_exits_2(self):
        err = io.StringIO()
        with mock.patch.object(ib.shutil, "which", return_value=None), redirect_stderr(err):
            self.assertEqual(ib.main(["--base", "m0"]), 2)
        self.assertIn("valgrind not found", err.getvalue())


if __name__ == "__main__":
    unittest.main()
