import io
import sys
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


def counts(ascii_ir, other_ir=1000.0, km_ir=None):
    d = {ASCII: ascii_ir, **{f: other_ir for f in OTHERS}}
    if km_ir is not None:
        d[KM] = km_ir
    return d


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


class GateTest(unittest.TestCase):
    def test_gate_passes_within_slack(self):
        head = counts(1100.0, km_ir=2000.0)
        self.assertEqual(ib.gate(counts(1000.0), head, 0.10, 3.0), [])

    def test_gate_fails_ascii_regression_over_slack(self):
        head = counts(1101.0, km_ir=2000.0)
        failures = ib.gate(counts(1000.0), head, 0.10, 3.0)
        self.assertEqual(len(failures), 1)
        self.assertIn(ASCII, failures[0])

    def test_gate_checks_every_ascii_fixture(self):
        head = counts(1000.0, km_ir=2000.0)
        head[OTHERS[1]] = 1200.0
        failures = ib.gate(counts(1000.0), head, 0.10, 3.0)
        self.assertEqual(len(failures), 1)
        self.assertIn(OTHERS[1], failures[0])

    def test_gate_fails_khmer_ratio(self):
        head = counts(1000.0, km_ir=3001.0)
        failures = ib.gate(counts(1000.0), head, 0.10, 3.0)
        self.assertEqual(len(failures), 1)
        self.assertIn("km", failures[0])
        self.assertEqual(ib.gate(counts(1000.0), counts(1000.0, km_ir=3000.0), 0.10, 3.0), [])


class MainTest(unittest.TestCase):
    def test_missing_valgrind_exits_2(self):
        err = io.StringIO()
        with mock.patch.object(ib.shutil, "which", return_value=None), redirect_stderr(err):
            self.assertEqual(ib.main(["--base", "m0"]), 2)
        self.assertIn("valgrind not found", err.getvalue())


if __name__ == "__main__":
    unittest.main()
