import sys, tempfile, unittest
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import check_file_sizes as cfs


def make(root, files):
    for rel, n in files.items():
        p = Path(root, rel)
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text("".join("// line\n" for _ in range(n)))


class CheckTest(unittest.TestCase):
    def run_check(self, files, exceptions=None):
        with tempfile.TemporaryDirectory() as d:
            make(d, files)
            return cfs.check(Path(d), {"limit": 1000, "exceptions": exceptions or {}})

    def test_new_file_over_limit_fails(self):
        self.assertEqual(self.run_check({"src/new.rs": 1001}),
                         ["src/new.rs: 1001 lines > limit 1000"])

    def test_budgeted_file_cannot_grow(self):
        self.assertEqual(self.run_check({"src/big.rs": 1501}, {"src/big.rs": 1500}),
                         ["src/big.rs: 1501 lines > budget 1500"])

    def test_budgeted_file_may_shrink(self):
        self.assertEqual(self.run_check({"src/big.rs": 1400}, {"src/big.rs": 1500}), [])

    def test_stale_exception_fails(self):
        self.assertEqual(self.run_check({}, {"src/gone.rs": 1100}),
                         ["src/gone.rs: in budget but missing; run --update"])

    def test_update_lowers_and_drops_never_raises(self):
        with tempfile.TemporaryDirectory() as d:
            make(d, {"src/big.rs": 1400, "src/small.rs": 900, "src/grew.rs": 1600})
            budget = {"limit": 1000, "exceptions": {
                "src/big.rs": 1500, "src/small.rs": 1200,
                "src/gone.rs": 1100, "src/grew.rs": 1500}}
            result = cfs.updated(Path(d), budget)
            self.assertEqual(result["exceptions"], {"src/big.rs": 1400, "src/grew.rs": 1500})
            self.assertEqual(result["limit"], 1000)

    def test_scans_crates_src_and_ignores_tests(self):
        files = {"crates/mmdr/src/x.rs": 1001, "tests/huge.rs": 5000,
                 "crates/mmdr/tests/huge.rs": 5000}
        self.assertEqual(self.run_check(files),
                         ["crates/mmdr/src/x.rs: 1001 lines > limit 1000"])


if __name__ == "__main__":
    unittest.main()
