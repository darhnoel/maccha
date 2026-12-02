import io, subprocess, sys, tempfile, unittest
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import check_element_wrappers as cew

BASE_SVG = '<svg><rect x="1"/></svg>\n'
WRAPPED = '<svg><g id="mmdr-node-A" data-mmdr-id="A" data-mmdr-kind="node"><rect x="1"/></g></svg>\n'


def git(root: Path, *args: str) -> None:
    subprocess.run(
        ["git", "-c", "user.name=t", "-c", "user.email=t@example.com", *args],
        cwd=root, check=True, capture_output=True,
    )


class CheckTest(unittest.TestCase):
    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self._tmp.cleanup)
        self.root = Path(self._tmp.name)
        snaps = self.root / "tests" / "snapshots"
        snaps.mkdir(parents=True)
        (snaps / "a.snap").write_text(BASE_SVG)
        (snaps / "b.snap").write_text(BASE_SVG)
        (snaps / "ENVIRONMENT.txt").write_text("fonts\n")
        git(self.root, "init", "-q")
        git(self.root, "add", ".")
        git(self.root, "commit", "-q", "-m", "base")
        git(self.root, "tag", "base")
        self.snaps = snaps

    def run_main(self, *args: str):
        out, err = io.StringIO(), io.StringIO()
        with redirect_stdout(out), redirect_stderr(err):
            code = cew.main(["--base", *args], root=self.root)
        return code, out.getvalue(), err.getvalue()

    def test_unchanged_snapshots_pass(self):
        self.assertEqual(self.run_main("base")[0], 0)

    def test_wrappers_alone_pass(self):
        (self.snaps / "a.snap").write_text(WRAPPED)
        self.assertEqual(self.run_main("base")[0], 0)

    def test_css_hooks_alone_pass(self):
        hooked = WRAPPED.replace("<rect", '<rect class="basic" style="fill:red !important"')
        hooked = hooked.replace('data-mmdr-kind="node">', 'data-mmdr-kind="node" class="node default">')
        (self.snaps / "a.snap").write_text(hooked)
        self.assertEqual(self.run_main("base")[0], 0)

    def test_a_base_that_already_has_wrappers_passes_when_unchanged(self):
        # A base recorded after the wrappers landed (a snapshot re-record for
        # a deliberate drawing change) has them too.
        (self.snaps / "a.snap").write_text(WRAPPED)
        git(self.root, "commit", "-q", "-am", "wrapped")
        git(self.root, "tag", "wrapped-base")
        self.assertEqual(self.run_main("wrapped-base")[0], 0)
        (self.snaps / "a.snap").write_text(WRAPPED.replace('x="1"', 'x="2"'))
        self.assertEqual(self.run_main("wrapped-base")[0], 1)

    def test_check_element_wrappers_reports_a_changed_byte(self):
        (self.snaps / "a.snap").write_text(WRAPPED.replace('x="1"', 'x="2"'))
        code, out, err = self.run_main("base")
        self.assertEqual(code, 1)
        self.assertIn("tests/snapshots/a.snap", out + err)
        self.assertNotIn("b.snap", out + err)

    def test_a_snapshot_missing_at_the_base_or_now_fails(self):
        (self.snaps / "c.snap").write_text(BASE_SVG)
        (self.snaps / "b.snap").unlink()
        code, out, err = self.run_main("base")
        self.assertEqual(code, 1)
        self.assertIn("c.snap", out + err)
        self.assertIn("b.snap", out + err)

    def test_a_class_token_lost_since_the_base_fails(self):
        classed = '<svg><path class="edgePath" d="M0 0"/></svg>\n'
        (self.snaps / "a.snap").write_text(classed)
        git(self.root, "commit", "-q", "-am", "classed")
        git(self.root, "tag", "classed")
        (self.snaps / "a.snap").write_text(classed.replace("edgePath", "edgePath flowchart-link"))
        self.assertEqual(self.run_main("classed")[0], 0)
        (self.snaps / "a.snap").write_text(classed.replace("edgePath", "flowchart-link"))
        code, out, err = self.run_main("classed")
        self.assertEqual(code, 1)
        self.assertIn("DIFF tests/snapshots/a.snap", out)
        self.assertIn("  class token lost: edgePath", out)

    def test_unknown_ref_exits_2(self):
        self.assertEqual(self.run_main("no-such-ref")[0], 2)


if __name__ == "__main__":
    unittest.main()
