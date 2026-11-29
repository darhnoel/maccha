import io
import sys
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import check_layout_imports as cli


class TreeTest(unittest.TestCase):
    def tree(self, files):
        """Write `files` ({path under src/layout: text}) into a temporary root."""
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name)
        for rel, text in files.items():
            path = root / "src" / "layout" / rel
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text)
        return root

    def run_main(self, argv):
        out, err = io.StringIO(), io.StringIO()
        with redirect_stdout(out), redirect_stderr(err):
            code = cli.main(argv)
        return code, out.getvalue(), err.getvalue()


GLOB_PARENT = {
    "mod.rs": "mod a;\nmod b;\nmod c;\nuse a::*;\n",
    "a.rs": "pub(super) fn seg() {}\n",
    "b.rs": "pub(super) fn seg() {}\n",
}


class ViolationsTest(TreeTest):
    def test_glob_outside_allowlist_fails(self):
        root = self.tree({"foo/child.rs": "use super::*;\n"})
        self.assertEqual(cli.violations(root), ["src/layout/foo/child.rs:1: glob import outside a test module"])

    def test_glob_in_tests_file_and_test_module_allowed(self):
        root = self.tree({
            "foo/tests.rs": "use super::*;\n",
            "foo/child.rs": "fn a() {}\n#[cfg(test)]\nmod tests {\n    use super::*;\n}\n",
        })
        self.assertEqual(cli.violations(root), [])

    def test_allowlisted_file_may_move_to_mod_rs(self):
        root = self.tree({"sequence/mod.rs": "use super::*;\n"})
        self.assertEqual(cli.violations(root), [])

    def test_homonym_call_without_named_import_fails(self):
        root = self.tree({"a.rs": "fn seg() {}\n", "b.rs": "fn seg() {}\n", "c.rs": "fn x() { seg() }\n"})
        self.assertEqual(cli.violations(root),
                         ["src/layout/c.rs: calls homonym `seg` with no local definition and no named import"])

    def test_homonym_through_globbing_parent_fails(self):
        root = self.tree({**GLOB_PARENT, "c.rs": "use super::seg;\nfn x() { seg() }\n"})
        self.assertEqual(cli.violations(root), [
            "src/layout/c.rs: imports homonym `seg` through glob-importing src/layout/mod.rs; "
            "import it from its defining module"])
        root = self.tree({**GLOB_PARENT, "c.rs": "use super::b::seg;\nfn x() { seg() }\n"})
        self.assertEqual(cli.violations(root), [])

    def test_bindings_report_names_defining_file(self):
        root = self.tree({**GLOB_PARENT, "c.rs": "use super::b::seg;\nfn x() { seg() }\n"})
        self.assertEqual(cli.bindings(root), ["src/layout/c.rs: seg -> src/layout/b.rs"])

    def test_use_tree_expansion_handles_alias_and_nesting(self):
        self.assertEqual(cli.use_bindings(Path("src/layout/x.rs"), "use super::{a, b::{c, d as e}};\n"),
                         {"a": "super::a", "c": "super::b::c", "e": "super::b::d"})

    # Extra cases beyond the brief.

    def test_local_definition_is_allowed_and_reported_local(self):
        root = self.tree({"a.rs": "fn seg() {}\n", "b.rs": "fn seg() {}\nfn x() { seg() }\n"})
        self.assertEqual(cli.violations(root), [])
        self.assertEqual(cli.bindings(root), ["src/layout/b.rs: seg -> local"])

    def test_test_module_calling_through_glob_fails(self):
        # The m2 hazard: layout/mod.rs's test module reaches the homonym through `use super::*`.
        root = self.tree({**GLOB_PARENT, "mod.rs": GLOB_PARENT["mod.rs"]
                          + "#[cfg(test)]\nmod tests {\n    use super::*;\n    fn t() { seg() }\n}\n"})
        self.assertEqual(cli.violations(root),
                         ["src/layout/mod.rs: calls homonym `seg` with no local definition and no named import"])
        self.assertEqual(cli.bindings(root), ["src/layout/mod.rs: seg -> glob:src/layout/mod.rs"])

    def test_indented_named_import_in_test_module_is_one_module_deeper(self):
        text = GLOB_PARENT["mod.rs"] + "mod tests {\n    use super::b::seg;\n    fn t() { seg() }\n}\n"
        root = self.tree({**GLOB_PARENT, "mod.rs": text})
        self.assertEqual(cli.violations(root), [])
        self.assertEqual(cli.bindings(root), ["src/layout/mod.rs: seg -> src/layout/b.rs"])

    def test_named_import_beside_glob_in_test_module(self):
        # The form used for the m2 fix in layout/mod.rs's test module.
        text = GLOB_PARENT["mod.rs"] + "mod tests {\n    use super::{b::seg, *};\n    fn t() { seg() }\n}\n"
        root = self.tree({**GLOB_PARENT, "mod.rs": text})
        self.assertEqual(cli.violations(root), [])
        self.assertEqual(cli.bindings(root), ["src/layout/mod.rs: seg -> src/layout/b.rs"])

    def test_named_reexport_is_followed(self):
        root = self.tree({
            "mod.rs": "mod a;\nmod b;\nmod c;\nmod d;\nuse a::*;\npub(super) use d::seg;\n",
            "a.rs": "pub(super) fn seg() {}\n",
            "b.rs": "fn seg() {}\n",
            "c.rs": "use super::seg;\nfn x() { seg() }\n",
            "d/mod.rs": "mod e;\npub(in crate::layout) use e::seg;\n",
            "d/e.rs": "pub(in crate::layout) fn seg() {}\n",
        })
        self.assertEqual(cli.bindings(root), ["src/layout/c.rs: seg -> src/layout/d/e.rs"])
        self.assertEqual(cli.violations(root), [])

    def test_glob_inside_braces_is_a_glob(self):
        root = self.tree({"foo/child.rs": "use super::{a, b::*};\n"})
        self.assertEqual(cli.violations(root), ["src/layout/foo/child.rs:1: glob import outside a test module"])

    def test_method_path_and_definition_are_not_calls(self):
        root = self.tree({"a.rs": "fn seg() {}\n", "b.rs": "fn seg() {}\n",
                          "c.rs": "fn x(p: P) { p.seg(); super::b::seg(); }\n// seg()\nfn y() { \"seg()\"; }\n"})
        self.assertEqual(cli.violations(root), [])

    def test_block_local_definition_covers_calls_in_its_block_only(self):
        # m2: layered_engine.rs nests `fn orient` inside the function that calls it.
        files = {"a.rs": "fn seg() {}\n", "b.rs": "fn seg() {}\n",
                 "c.rs": "fn x() {\n    fn seg() {}\n    seg();\n}\n"}
        root = self.tree(files)
        self.assertEqual(cli.violations(root), [])
        self.assertEqual(cli.bindings(root), ["src/layout/c.rs: seg -> local"])
        root = self.tree({**files, "c.rs": files["c.rs"] + "fn y() { seg() }\n"})
        self.assertEqual(cli.violations(root),
                         ["src/layout/c.rs: calls homonym `seg` with no local definition and no named import"])

    def test_impl_method_is_not_a_local_definition(self):
        root = self.tree({"a.rs": "fn seg() {}\n", "b.rs": "fn seg() {}\n",
                          "c.rs": "impl S {\n    fn seg() {}\n    fn t() { seg() }\n}\n"})
        self.assertEqual(cli.violations(root),
                         ["src/layout/c.rs: calls homonym `seg` with no local definition and no named import"])

    def test_all_caps_const_is_used_without_parentheses(self):
        root = self.tree({"a.rs": "const PAD: f32 = 1.0;\n", "b.rs": "pub(super) static PAD: f32 = 2.0;\n",
                          "c.rs": "fn x() -> f32 { PAD * 2.0 }\n"})
        self.assertEqual(cli.violations(root),
                         ["src/layout/c.rs: calls homonym `PAD` with no local definition and no named import"])

    def test_qualified_call_through_globbing_parent_fails(self):
        root = self.tree({**GLOB_PARENT, "c.rs": "fn x() { super::seg() }\n"})
        self.assertEqual(cli.violations(root), [
            "src/layout/c.rs: calls homonym `seg` through glob-importing src/layout/mod.rs; "
            "import it from its defining module"])

    def test_tests_files_do_not_define_homonyms(self):
        root = self.tree({"a.rs": "fn seg() {}\n", "x/tests.rs": "fn seg() {}\n", "c.rs": "fn x() { seg() }\n"})
        self.assertEqual(cli.homonyms(root), {})
        self.assertEqual(cli.violations(root), [])

    def test_homonyms_lists_defining_files(self):
        root = self.tree({"a.rs": "pub const fn seg() {}\n", "b/mod.rs": "fn seg() {}\nimpl S {\n    fn seg() {}\n}\n"})
        self.assertEqual(cli.homonyms(root), {"seg": ["src/layout/a.rs", "src/layout/b/mod.rs"]})


CALL_VIA_GLOB = "src/layout/sequence.rs: calls homonym `seg` with no local definition and no named import"


class ScopeTest(TreeTest):
    """Fix round 1: imports and definitions cover only the uses in their scope."""

    GLOB_CHILD = {"mod.rs": "mod a;\nmod b;\nmod sequence;\nuse a::*;\n", "a.rs": "pub(super) fn seg() {}\n",
                  "b.rs": "pub(super) fn seg() {}\n"}

    def child(self, text):
        return self.tree({**self.GLOB_CHILD, "sequence.rs": "use super::*;\n" + text})

    def test_test_module_import_does_not_cover_a_non_test_call(self):  # F1
        root = self.child("fn x() { seg() }\n#[cfg(test)]\nmod tests {\n    use super::super::b::seg;\n"
                          "    fn t() { seg() }\n}\n")
        self.assertEqual(cli.violations(root), [CALL_VIA_GLOB])
        self.assertEqual(cli.bindings(root), ["src/layout/sequence.rs: seg -> glob:src/layout/sequence.rs",
                                              "src/layout/sequence.rs: seg -> src/layout/b.rs"])

    def test_function_local_import_covers_its_block_only(self):  # F1
        root = self.child("fn x() {\n    use super::b::seg;\n    seg();\n}\nfn y() { seg() }\n")
        self.assertEqual(cli.violations(root), [CALL_VIA_GLOB])
        root = self.child("fn x() {\n    use super::b::seg;\n    seg();\n}\n")
        self.assertEqual(cli.violations(root), [])
        self.assertEqual(cli.bindings(root), ["src/layout/sequence.rs: seg -> src/layout/b.rs"])

    def test_cfg_gated_import_does_not_cover_an_unconditional_call(self):  # F1
        gated = "src/layout/sequence.rs: calls homonym `seg` where its only definition or named import is cfg-gated"
        for cfg in ("test", "debug_assertions"):
            root = self.child(f"#[cfg({cfg})]\nuse super::b::seg;\nfn x() {{ seg() }}\n")
            self.assertEqual(cli.violations(root), [gated], cfg)
            self.assertEqual(cli.bindings(root), ["src/layout/sequence.rs: seg -> cfg-gated"])

    def test_cfg_gated_import_covers_a_call_under_the_same_cfg(self):  # F1
        root = self.child("#[cfg(test)]\nuse super::b::seg;\n#[cfg(test)]\nmod tests {\n    use super::*;\n"
                          "    fn t() { seg() }\n}\n")
        self.assertEqual(cli.violations(root), [])
        self.assertEqual(cli.bindings(root), ["src/layout/sequence.rs: seg -> src/layout/b.rs"])

    def test_cfg_gated_local_definition(self):  # F1
        gated = "src/layout/sequence.rs: calls homonym `seg` where its only definition or named import is cfg-gated"
        root = self.child("#[cfg(debug_assertions)]\nfn seg() {}\nfn x() { seg() }\n")
        self.assertEqual(cli.violations(root), [gated])
        root = self.child("#[cfg(debug_assertions)]\nfn seg() {}\n#[cfg(not(debug_assertions))]\nfn seg() {}\n"
                          "fn x() { seg() }\n")
        self.assertEqual(cli.violations(root), [])
        self.assertEqual(cli.bindings(root), ["src/layout/sequence.rs: seg -> local"])

    def test_test_module_import_of_own_definition_is_local(self):
        # m2: flowchart/finalize.rs's test module has `use super::segment_intersects_rect;`.
        root = self.child("fn seg() {}\nfn x() { seg() }\nmod tests {\n    use super::seg;\n    fn t() { seg() }\n}\n")
        self.assertEqual(cli.violations(root), [])
        self.assertEqual(cli.bindings(root), ["src/layout/sequence.rs: seg -> local"])

    def test_turbofish_call(self):  # F2
        root = self.child("fn x() { seg::<f32>(1.0) }\n")
        self.assertEqual(cli.violations(root), [CALL_VIA_GLOB])
        root = self.tree({**self.GLOB_CHILD, "sequence.rs": "fn x() { super::seg :: < Vec<f32> > (1.0) }\n"})
        self.assertEqual(cli.violations(root), [
            "src/layout/sequence.rs: calls homonym `seg` through glob-importing src/layout/mod.rs; "
            "import it from its defining module"])

    def test_module_alias_qualified_call(self):  # F3
        msg = ("src/layout/sequence.rs: calls homonym `seg` through glob-importing src/layout/mod.rs; "
               "import it from its defining module")
        for head in ("use crate::layout;\n", "use super::super::layout as l;\n", "use super as l;\n"):
            call = "layout" if "as l" not in head else "l"
            root = self.tree({**self.GLOB_CHILD, "sequence.rs": f"{head}fn x() {{ {call}::seg() }}\n"})
            self.assertEqual(cli.violations(root), [msg], head)
        root = self.tree({**self.GLOB_CHILD, "sequence.rs": "use super::b as l;\nfn x() { l::seg() }\n"})
        self.assertEqual(cli.violations(root), [])

    def test_value_use(self):  # F4
        for body in ("fn x(v: &[P]) -> bool { v.iter().any(seg) }\n", "fn x() { let f = seg; f() }\n"):
            root = self.child(body)
            self.assertEqual(cli.violations(root), [CALL_VIA_GLOB], body)
        root = self.tree({**self.GLOB_CHILD, "sequence.rs": "fn x() { let f = super::seg; }\n"})
        self.assertEqual(len(cli.violations(root)), 1)

    def test_value_use_exclusions(self):  # F4: fields, bindings, methods and paths are not uses
        root = self.child("struct S { seg: f32 }\nfn x(s: S, seg: u8) { let seg = s.seg; let t = S { seg: 1.0 };"
                          " s . seg(); seg!(); seg::inner(); Foo::seg(); }\n")
        self.assertEqual(cli.violations(root), [])


class ResolveTest(TreeTest):
    def test_resolve_forms(self):
        root = self.tree({**GLOB_PARENT, "c.rs": ""})
        c = Path("src/layout/c.rs")
        self.assertEqual(cli.resolve(root, c, "super::b::seg"), "src/layout/b.rs")
        self.assertEqual(cli.resolve(root, c, "crate::layout::b::seg"), "src/layout/b.rs")
        self.assertEqual(cli.resolve(root, c, "super::seg"), "glob:src/layout/mod.rs")
        self.assertEqual(cli.resolve(root, Path("src/layout/mod.rs"), "b::seg"), "src/layout/b.rs")
        self.assertIsNone(cli.resolve(root, c, "std::cmp::Ordering"))
        self.assertIsNone(cli.resolve(root, c, "super::super::super::x"))

    def test_use_bindings_forms(self):
        text = ("use crate::layout::{self as l, geometry::{self, f}};\n"
                "pub(in crate::layout) use child::{\n    g,\n    h as _,\n};\n"
                "mod tests {\n    use super::k;\n    use super::super::m;\n}\n"
                "fn f() {\n    use super::n;\n}\n")
        self.assertEqual(cli.use_bindings(Path("src/layout/x.rs"), text), {
            "l": "crate::layout", "geometry": "crate::layout::geometry", "f": "crate::layout::geometry::f",
            "g": "child::g", "k": "self::k", "m": "super::m", "n": "super::n"})


class MainTest(TreeTest):
    def test_main_reports_and_exits_1(self):
        root = self.tree({"a.rs": "fn seg() {}\n", "b.rs": "fn seg() {}\n", "c.rs": "fn x() { seg() }\n"})
        code, out, _ = self.run_main(["--root", str(root)])
        self.assertEqual(code, 1)
        self.assertEqual(out.splitlines()[-1], "1 violations")

    def test_main_clean_exits_0(self):
        root = self.tree({"a.rs": "fn seg() {}\n"})
        self.assertEqual(self.run_main(["--root", str(root)])[:2], (0, "0 violations\n"))

    def test_main_bindings(self):
        root = self.tree({**GLOB_PARENT, "c.rs": "use super::b::seg;\nfn x() { seg() }\n"})
        self.assertEqual(self.run_main(["--root", str(root), "--bindings"])[:2],
                         (0, "src/layout/c.rs: seg -> src/layout/b.rs\n"))

    def test_tool_error_exits_2(self):
        root = self.tree({"a.rs": "fn x() { \"unterminated }\n"})
        code, _, err = self.run_main(["--root", str(root)])
        self.assertEqual(code, 2)
        self.assertIn("a.rs", err)


if __name__ == "__main__":
    unittest.main()
