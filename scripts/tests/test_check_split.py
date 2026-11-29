import io
import os
import subprocess
import sys
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import check_split as cs


class CompareTextsTest(unittest.TestCase):
    def test_visibility_and_path_prefix_edits_are_ignored(self):
        old = {"src/layout/x.rs": "fn a() { super::super::geometry::f() }\n"}
        new = {"src/layout/x/mod.rs": "mod c;\n", "src/layout/x/c.rs": "pub(super) fn a() { crate::layout::geometry::f() }\n"}
        self.assertEqual(cs.compare_texts(old, new), [])

    def test_body_edit_is_reported(self):
        self.assertEqual(cs.compare_texts({"x.rs": "fn a() { 1 }\n"}, {"x/mod.rs": "fn a() { 2 }\n"})[0], "CHANGED fn a")

    def test_missing_added_and_duplicate(self):
        out = cs.compare_texts({"x.rs": "fn a() {}\nfn b() {}\n"}, {"x/mod.rs": "fn a() {}\nfn c() {}\n", "x/d.rs": "fn a() {}\n"})
        self.assertEqual(sorted(l.split(" (")[0] for l in out), ["ADDED fn c", "DUPLICATE fn a", "MISSING fn b"])

    def test_test_module_matches_tests_file(self):
        old = {"x.rs": "fn a() {}\n#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn t() { a() }\n}\n"}
        new = {"x/mod.rs": "fn a() {}\n#[cfg(test)]\nmod tests;\n", "x/tests.rs": "use super::*;\nuse super::c::q;\n#[test]\nfn t() { a() }\n"}
        self.assertEqual(cs.compare_texts(old, new), [])

    def test_include_str_depth_is_a_path_edit(self):
        old = {"x.rs": 'fn a() { include_str!("../../tests/f.mmd"); }\n'}
        new = {"x/m.rs": 'fn a() { include_str!("../../../tests/f.mmd"); }\n'}
        self.assertEqual(cs.compare_texts(old, new), [])

    def test_dropped_comment_is_a_change(self):
        self.assertEqual(cs.compare_texts({"x.rs": "// why\nfn a() {}\n"}, {"x/mod.rs": "fn a() {}\n"}), ["CHANGED fn a"])

    # Extra cases beyond the brief.

    def test_duplicate_names_both_files(self):
        out = cs.compare_texts({"x.rs": "fn a() {}\n"}, {"x/mod.rs": "fn a() {}\n", "x/d.rs": "fn a() {}\n"})
        self.assertEqual(out, ["DUPLICATE fn a (x/d.rs, x/mod.rs)"])

    def test_visibility_change_off_the_declaration_line_is_a_change(self):
        old = {"x.rs": "struct S {\n    a: u8,\n}\n"}
        new = {"x/mod.rs": "struct S {\n    pub(super) a: u8,\n}\n"}
        self.assertEqual(cs.compare_texts(old, new), ["CHANGED struct S"])

    def test_visibility_after_attributes_and_docs_is_ignored(self):
        old = {"x.rs": "/// d\n#[allow(\n    x\n)]\nfn a() {}\n"}
        new = {"x/c.rs": "/// d\n#[allow(\n    x\n)]\npub(in crate::layout) fn a() {}\n"}
        self.assertEqual(cs.compare_texts(old, new), [])

    def test_trailing_whitespace_is_ignored(self):
        self.assertEqual(cs.compare_texts({"x.rs": "fn a() {   \n}\n"}, {"x/m.rs": "fn a() {\n}\n"}), [])

    def test_reindented_body_is_a_change(self):
        self.assertEqual(cs.compare_texts({"x.rs": "fn a() {\n    1\n}\n"}, {"x/m.rs": "fn a() {\n  1\n}\n"}),
                         ["CHANGED fn a"])

    def test_sibling_path_rewritten_as_absolute_is_ignored(self):
        old = {"src/layout/flowchart/e.rs": "fn a() { super::path_cleanup::f() }\n"}
        new = {"src/layout/flowchart/e/c.rs": "fn a() { crate::layout::flowchart::path_cleanup::f() }\n"}
        self.assertEqual(cs.compare_texts(old, new), [])

    def test_absolute_path_to_a_different_module_is_a_change(self):
        old = {"src/layout/flowchart/e.rs": "fn a() { super::path_cleanup::f() }\n"}
        new = {"src/layout/flowchart/e/c.rs": "fn a() { crate::layout::routing::path_cleanup::f() }\n"}
        self.assertEqual(cs.compare_texts(old, new), ["CHANGED fn a"])

    def test_use_items_and_mod_declarations_are_excluded(self):
        old = {"x.rs": "use a::b;\nfn a() {}\n"}
        new = {"x/mod.rs": "use a::c;\nmod k;\npub(super) use k::a;\n", "x/k.rs": "use super::*;\nfn a() {}\n"}
        self.assertEqual(cs.compare_texts(old, new), [])

    def test_repeated_impl_blocks_may_go_to_different_files(self):
        old = {"x.rs": "impl A {\n    fn p() {}\n}\nimpl A {\n    fn q() {}\n}\n"}
        new = {"x/a.rs": "impl A {\n    fn q() {}\n}\n", "x/b.rs": "impl A {\n    fn p() {}\n}\n"}
        self.assertEqual(cs.compare_texts(old, new), [])

    def test_inline_test_module_body_edit_is_reported(self):
        old = {"x.rs": "#[cfg(test)]\nmod tests {\n    #[test]\n    fn t() { 1; }\n}\n"}
        new = {"x/mod.rs": "#[cfg(test)]\nmod tests;\n", "x/tests.rs": "#[test]\nfn t() { 2; }\n"}
        self.assertEqual(cs.compare_texts(old, new), ["CHANGED tests::fn t"])

    def test_tests_directory_files_are_prefixed(self):
        old = {"x.rs": "#[cfg(test)]\nmod tests {\n    #[test]\n    fn t() {}\n}\n"}
        new = {"x/mod.rs": "#[cfg(test)]\nmod tests;\n", "x/tests/mod.rs": "mod part;\n",
               "x/tests/part.rs": "#[test]\nfn t() {}\n"}
        self.assertEqual(cs.compare_texts(old, new), [])

    # Fix round 1 (F1): the test module's declaration is compared, and a
    # tests file must be declared by its parent.

    T = "#[cfg(test)]\nmod tests {\n    #[test]\n    fn t() {}\n}\n"
    TESTS_RS = "#[test]\nfn t() {}\n"

    def test_attribute_dropped_from_test_module_is_reported(self):  # probe 3
        old = {"x.rs": "#[cfg(test)]\n#[allow(clippy::float_cmp)]\nmod tests {\n    #[test]\n    fn t() {}\n}\n"}
        new = {"x/mod.rs": "#[cfg(test)]\nmod tests;\n", "x/tests.rs": self.TESTS_RS}
        self.assertEqual(cs.compare_texts(old, new), ["CHANGED mod tests"])

    def test_attribute_kept_on_test_module_declaration_is_clean(self):
        old = {"x.rs": "#[cfg(test)]\n#[allow(clippy::float_cmp)]\nmod tests {\n    #[test]\n    fn t() {}\n}\n"}
        new = {"x/mod.rs": "#[cfg(test)]\n#[allow(clippy::float_cmp)]\nmod tests;\n", "x/tests.rs": self.TESTS_RS}
        self.assertEqual(cs.compare_texts(old, new), [])

    def test_cfg_test_dropped_from_declaration_is_reported(self):  # probe 4
        new = {"x/mod.rs": "mod tests;\n", "x/tests.rs": self.TESTS_RS}
        self.assertEqual(cs.compare_texts({"x.rs": self.T}, new), ["CHANGED mod tests"])

    def test_comment_before_test_module_dropped_is_reported(self):  # probe 5
        new = {"x/mod.rs": "#[cfg(test)]\nmod tests;\n", "x/tests.rs": self.TESTS_RS}
        self.assertEqual(cs.compare_texts({"x.rs": "// keep me\n" + self.T}, new), ["CHANGED mod tests"])

    def test_comments_on_brace_lines_dropped_are_reported(self):  # probe 6
        old = {"x.rs": "#[cfg(test)]\nmod tests { // why\n    #[test]\n    fn t() {}\n} // end\n"}
        new = {"x/mod.rs": "#[cfg(test)]\nmod tests;\n", "x/tests.rs": self.TESTS_RS}
        self.assertEqual(cs.compare_texts(old, new), ["CHANGED mod tests"])

    def test_comments_on_brace_lines_kept_on_declaration_are_clean(self):
        old = {"x.rs": "#[cfg(test)]\nmod tests { // why\n    #[test]\n    fn t() {}\n} // end\n"}
        new = {"x/mod.rs": "#[cfg(test)]\nmod tests; // why // end\n", "x/tests.rs": self.TESTS_RS}
        self.assertEqual(cs.compare_texts(old, new), [])

    def test_undeclared_tests_file_is_reported(self):  # probe 15
        out = cs.compare_texts({"x.rs": self.T}, {"x/mod.rs": "", "x/tests.rs": self.TESTS_RS})
        self.assertEqual(out, ["MISSING mod tests", "ORPHAN x/tests.rs (no `mod tests;` in x/mod.rs)"])

    def test_tests_file_without_its_parent_is_reported(self):
        out = cs.compare_texts({"x.rs": self.T}, {"x/tests.rs": self.TESTS_RS})
        self.assertEqual(out, ["MISSING mod tests", "ORPHAN x/tests.rs (no `mod tests;` in x/mod.rs or x.rs)"])

    def test_tests_file_declared_by_sibling_module_file(self):
        new = {"x.rs": "#[cfg(test)]\nmod tests;\n", "x/tests.rs": self.TESTS_RS}
        self.assertEqual(cs.compare_texts({"x.rs": self.T}, new), [])

    def test_undeclared_file_in_tests_directory_is_reported(self):
        new = {"x/mod.rs": "#[cfg(test)]\nmod tests;\n", "x/tests/mod.rs": "", "x/tests/part.rs": self.TESTS_RS}
        self.assertEqual(cs.compare_texts({"x.rs": self.T}, new),
                         ["ORPHAN x/tests/part.rs (no `mod part;` in x/tests/mod.rs)"])

    def test_inline_test_module_kept_inline_is_clean(self):
        self.assertEqual(cs.compare_texts({"x.rs": "// c\n" + self.T}, {"x/mod.rs": "// c\n" + self.T}), [])

    def test_path_prefix_inside_a_string_is_a_change(self):  # reviewer probe 1
        old = {"x.rs": 'fn a() { let s = "super::x"; }\n'}
        new = {"x/c.rs": 'fn a() { let s = "crate::layout::x"; }\n'}
        self.assertEqual(cs.compare_texts(old, new), ["CHANGED fn a"])

    def test_path_prefix_in_a_doc_comment_is_a_path_edit(self):
        old = {"x.rs": "/// See [`super::f`].\nfn a() {}\n"}
        new = {"x/c.rs": "/// See [`crate::layout::f`].\nfn a() {}\n"}
        self.assertEqual(cs.compare_texts(old, new), [])

    def test_lossy_path_match_is_noted_but_not_a_finding(self):
        old = {"src/layout/x.rs": "fn a() { super::f() }\nfn b() { super::g() }\n"}
        new = {"src/layout/x/c.rs": "fn a() { super::f() }\nfn b() { crate::layout::g() }\n"}
        findings, notes, _, _ = cs.compare(old, new)
        self.assertEqual((findings, notes), ([], ["PATHS fn a"]))

    def test_identical_files_compare_clean(self):
        text = Path(__file__).resolve().parents[2].joinpath("src/layout/geometry.rs").read_text()
        self.assertEqual(cs.compare_texts({"src/layout/geometry.rs": text}, {"src/layout/geometry.rs": text}), [])


class HeaderRewrapTest(unittest.TestCase):
    """rustfmt re-wraps a signature that a visibility edit pushes past 100 columns."""

    ONE_LINE = "fn check(errors: &mut Vec<E>, path: &str, value: f32) {\n    body(errors, path, value);\n}\n"
    WRAPPED = ("pub(super) fn check(\n    errors: &mut Vec<E>,\n    path: &str,\n    value: f32,\n) {\n"
               "    body(errors, path, value);\n}\n")

    def compare(self, old, new):
        return cs.compare_texts({"src/layout/x.rs": old}, {"src/layout/x/c.rs": new})

    def test_wrapped_signature_with_trailing_comma_is_ignored(self):
        self.assertEqual(self.compare(self.ONE_LINE, self.WRAPPED), [])

    def test_wrapped_generic_params_are_ignored(self):
        old = "fn pair<T: Copy, U>(a: T, b: U) -> (T, U) where T: Clone {\n    (a, b)\n}\n"
        new = ("pub(super) fn pair<\n    T: Copy,\n    U,\n>(\n    a: T,\n    b: U,\n) -> (T, U)\n"
               "where T: Clone {\n    (a, b)\n}\n")
        self.assertEqual(self.compare(old, new), [])

    def test_wrapped_body_less_item_is_ignored(self):
        old = "type Pair<T, U> = (T, U);\n"
        new = "pub(super) type Pair<\n    T,\n    U,\n> = (T, U);\n"
        self.assertEqual(self.compare(old, new), [])

    def test_header_token_changes_are_still_reported(self):
        wrapped_header = self.WRAPPED.split(") {")[0]
        cases = {
            "type": wrapped_header.replace("value: f32", "value: f64"),
            "param order": wrapped_header.replace("    path: &str,\n    value: f32,", "    value: f32,\n    path: &str,"),
            "extra param": wrapped_header.replace("value: f32,", "value: f32,\n    extra: u8,"),
            "return type": wrapped_header + ") -> u8",
            "where clause": wrapped_header + ") where E: Copy",
        }
        for what, header in cases.items():
            with self.subTest(what):
                new = header + (" {" if header.endswith(("u8", "Copy")) else ") {") + self.WRAPPED.split(") {", 1)[1]
                self.assertEqual(self.compare(self.ONE_LINE, new), ["CHANGED fn check"])

    def test_renamed_item_is_still_reported(self):
        new = self.WRAPPED.replace("fn check(", "fn checked(")
        self.assertEqual(sorted(self.compare(self.ONE_LINE, new)), ["ADDED fn checked", "MISSING fn check"])

    def test_attribute_change_is_still_reported(self):
        old = "#[allow(clippy::too_many_arguments)]\n" + self.ONE_LINE
        new = "#[allow(clippy::too_many_lines)]\n" + self.WRAPPED
        self.assertEqual(self.compare(old, new), ["CHANGED fn check"])

    def test_body_whitespace_change_after_rewrap_is_still_reported(self):
        new = self.WRAPPED.replace("body(errors, path, value)", "body(errors,  path, value)")
        self.assertEqual(self.compare(self.ONE_LINE, new), ["CHANGED fn check"])
        new = self.WRAPPED.replace("    body(", "  body(")
        self.assertEqual(self.compare(self.ONE_LINE, new), ["CHANGED fn check"])

    def test_one_element_tuple_comma_is_kept(self):
        self.assertEqual(self.compare("fn a(x: (u8,)) {}\n", "fn a(x: (u8)) {}\n"), ["CHANGED fn a"])

    def test_one_element_tuple_comma_in_type_and_const_headers_is_kept(self):
        cases = {
            "type": ("type A = (u8);\n", "type A = (\n    u8,\n);\n", "CHANGED type A"),
            "const": ("const A: (u8) = 1;\n", "const A: (\n    u8,\n) = 1;\n", "CHANGED const A"),
            "static": ("static A: (u8) = 1;\n", "static A: (\n    u8,\n) = 1;\n", "CHANGED static A"),
            "tuple in a fn parameter": ("fn a(x: (u8)) {}\n", "fn a(\n    x: (\n        u8,\n    ),\n) {}\n", "CHANGED fn a"),
            "tuple in a generic argument": ("fn a(x: Vec<(u8)>) {}\n", "fn a(\n    x: Vec<\n        (\n            u8,\n        ),\n    >,\n) {}\n", "CHANGED fn a"),
            "tuple return type": ("fn a() -> (u8) {}\n", "fn a() -> (\n    u8,\n) {}\n", "CHANGED fn a"),
        }
        for what, (old, new, finding) in cases.items():
            with self.subTest(what):
                self.assertEqual(self.compare(old, new), [finding])

    def test_wrapped_generic_argument_list_in_a_type_alias_is_ignored(self):
        old = "type A = Vec<u8>;\n"
        new = "type A = Vec<\n    u8,\n>;\n"
        self.assertEqual(self.compare(old, new), [])

    def test_header_with_a_comment_is_compared_exactly(self):
        old = "fn a(x: u8, // note\n    y: u8) {\n}\n"
        new = "fn a(x: u8, // note y: u8\n) {\n}\n"
        self.assertEqual(self.compare(old, new), ["CHANGED fn a"])


class TestBodyTokenwiseTest(unittest.TestCase):
    """Dedenting a test module lets rustfmt re-flow its bodies; only whitespace may differ."""

    WRAPPED = ("#[test]\nfn t() {\n    assert_eq!(\n        f(\n            &a[0],\n            &b,\n        ),\n"
               "        0,\n        \"msg  x\"\n    );\n}\n")
    COLLAPSED = "#[test]\nfn t() {\n    assert_eq!(f(&a[0], &b,), 0, \"msg  x\");\n}\n"

    def compare(self, old_body, new_body):
        old = {"x.rs": "#[cfg(test)]\nmod tests {\n" + "".join(("    " + l if l else l) + "\n" for l in old_body.splitlines()) + "}\n"}
        new = {"x/mod.rs": "#[cfg(test)]\nmod tests;\n", "x/tests.rs": new_body}
        return cs.compare_texts(old, new)

    def test_wrapped_assert_equals_its_collapsed_form(self):
        self.assertEqual(self.compare(self.WRAPPED, self.COLLAPSED), [])

    def test_token_change_in_a_test_body_is_reported(self):
        for old, new in (("&b,", "&c,"), ("0,", "1,"), ("&a[0]", "&a[1]"), ("f(", "g("), ("0,", "0 + 1,"),
                         ("msg  x", "msg x")):
            self.assertEqual(self.compare(self.WRAPPED, self.COLLAPSED.replace(old, new)), ["CHANGED tests::fn t"], (old, new))

    def test_comma_removal_before_a_closing_bracket_is_ignored_but_not_elsewhere(self):
        self.assertEqual(self.compare(self.WRAPPED, self.COLLAPSED.replace("&b,)", "&b)")), [])
        self.assertEqual(self.compare(self.WRAPPED, self.COLLAPSED.replace("&b,)", "&b)").replace("&a[0], ", "&a[0] ")),
                         ["CHANGED tests::fn t"])

    def test_line_comment_swallowing_the_next_statement_is_reported(self):
        for comment in ("// note", "/// a"):
            old = "#[test]\nfn t() {\n    %s\n    x += 1;\n}\n" % comment
            new = "#[test]\nfn t() {\n    %s x += 1;\n}\n" % comment
            self.assertEqual(self.compare(old, new), ["CHANGED tests::fn t"], comment)
            self.assertEqual(self.compare(old, old), [], comment)

    def test_one_element_tuple_comma_in_a_test_body_is_kept(self):
        old = "#[test]\nfn t() {\n    let v = (a,);\n}\n"
        self.assertEqual(self.compare(old, old.replace("(a,)", "(a)")), ["CHANGED tests::fn t"])
        self.assertEqual(self.compare(old.replace("(a,)", "(a)"), old), ["CHANGED tests::fn t"])

    def test_wrapped_call_with_trailing_comma_equals_collapsed_forms(self):
        old = "#[test]\nfn t() {\n    f(\n        a,\n        b,\n    );\n    g(\n        c,\n    )\n}\n"
        for new in ("#[test]\nfn t() {\n    f(a, b);\n    g(c)\n}\n",
                    "#[test]\nfn t() {\n    f(a, b,);\n    g(c,)\n}\n"):
            self.assertEqual(self.compare(old, new), [])

    def test_same_whitespace_change_in_a_non_test_function_is_reported(self):
        wrapped = self.WRAPPED.replace("#[test]\n", "")
        collapsed = self.COLLAPSED.replace("#[test]\n", "")
        self.assertEqual(cs.compare_texts({"x.rs": wrapped}, {"x/mod.rs": collapsed}), ["CHANGED fn t"])


class NormalizedTest(unittest.TestCase):
    def test_visibility_forms(self):
        for vis in ["pub ", "pub(crate) ", "pub(super) ", "pub(in crate::layout) ", "pub( in super::super ) "]:
            self.assertEqual(cs.normalized(vis + "fn a() {}\n"), "fn a() {}\n")

    def test_path_runs(self):
        self.assertEqual(cs.normalized("fn a() { super::super::x(); self::y(); crate::layout::z(); }\n"),
                         "fn a() { ⟨p⟩::x(); ⟨p⟩::y(); ⟨p⟩::z(); }\n")

    def test_path_inside_identifier_is_kept(self):
        self.assertEqual(cs.normalized("fn a() { my_super::x(); }\n"), "fn a() { my_super::x(); }\n")

    def test_include_str_run(self):
        self.assertEqual(cs.normalized('const S: &str = include_str!(\n    "../../t/f.mmd"\n);\n'),
                         'const S: &str = include_str!(\n    "⟨r⟩t/f.mmd"\n);\n')

    def test_trailing_whitespace(self):
        self.assertEqual(cs.normalized("fn a() {  \n}\t\n"), "fn a() {\n}\n")


class CliTest(unittest.TestCase):
    def run_main(self, argv, cwd):
        out = io.StringIO()
        old = os.getcwd()
        os.chdir(cwd)
        try:
            with redirect_stdout(out), redirect_stderr(io.StringIO()):
                code = cs.main(argv)
        finally:
            os.chdir(old)
        return code, out.getvalue()

    def git(self, cwd, *args):
        subprocess.run(["git", *args], cwd=cwd, check=True, capture_output=True)

    def test_list_prints_items_without_use_lines(self):
        with tempfile.TemporaryDirectory() as d:
            Path(d, "x.rs").write_text("use a::b;\n\nfn f() {\n}\n#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn t() {}\n}\n")
            code, out = self.run_main(["--list", "x.rs"], d)
        self.assertEqual(code, 0)
        self.assertEqual(out, "3-4 fn f\n5-10 mod tests\n8-9 tests::fn t\n")

    def test_compare_against_git_ref(self):
        with tempfile.TemporaryDirectory() as d:
            self.git(d, "init", "-q")
            Path(d, "src/layout").mkdir(parents=True)
            Path(d, "src/layout/x.rs").write_text("fn a() { super::g() }\nfn b() {}\n")
            self.git(d, "add", "-A")
            self.git(d, "-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "base")
            os.remove(Path(d, "src/layout/x.rs"))
            Path(d, "src/layout/x").mkdir()
            Path(d, "src/layout/x/mod.rs").write_text("mod c;\nfn b() {}\n")
            Path(d, "src/layout/x/c.rs").write_text("pub(super) fn a() { crate::layout::g() }\n")
            code, out = self.run_main(["--base", "HEAD", "--old", "src/layout/x.rs", "--new", "src/layout/x"], d)
            self.assertEqual((code, out), (0, "2 items, 0 missing, 0 added, 0 changed\n"))
            Path(d, "src/layout/x/mod.rs").write_text("mod c;\nfn b() { }\n")
            code, out = self.run_main(["--base", "HEAD", "--old", "src/layout/x.rs", "--new", "src/layout/x"], d)
        self.assertEqual(code, 1)
        self.assertTrue(out.startswith("CHANGED fn b\n--- "), out)
        self.assertTrue(out.endswith("2 items, 0 missing, 0 added, 1 changed\n"), out)

    def test_bad_ref_is_a_tool_error(self):
        with tempfile.TemporaryDirectory() as d:
            self.git(d, "init", "-q")
            Path(d, "x.rs").write_text("fn a() {}\n")
            code, _ = self.run_main(["--base", "nope", "--old", "x.rs", "--new", "x.rs"], d)
        self.assertEqual(code, 2)


if __name__ == "__main__":
    unittest.main()
