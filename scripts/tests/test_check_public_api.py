import contextlib
import io
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import check_public_api as cpa


class ApiSurfaceTest(unittest.TestCase):
    def test_pub_use_tree_with_rename_and_nesting(self):
        self.assertEqual(cpa.api_surface("pub use a::{B, c::{D as E}};", {}), ["B", "E"])

    def test_cfg_feature_is_recorded(self):
        text = '#[cfg(feature = "scene")]\npub use scene::Scene;\n'
        self.assertEqual(cpa.api_surface(text, {}), ["Scene [feature=scene]"])

    def test_private_and_crate_items_are_ignored(self):
        text = "mod a;\npub(crate) fn f() {}\npub(crate) use x::Y;\n"
        self.assertEqual(cpa.api_surface(text, {}), [])

    def test_doc_hidden_internal_module_is_skipped(self):
        text = "#[doc(hidden)]\npub mod __internal { pub use crate::x::*; }\n"
        self.assertEqual(cpa.api_surface(text, {}), [])

    def test_doc_hidden_module_with_unsupported_cfg_is_skipped(self):
        text = ("pub use error::Error;\n"
                "#[doc(hidden)]\n#[cfg(not(mermaidrs_api_check))]\n"
                '#[path = "internal.rs"]\npub mod __internal;\n')
        self.assertEqual(cpa.api_surface(text, {}), ["Error"])

    def test_doc_hidden_fn_is_still_listed(self):
        self.assertEqual(cpa.api_surface("#[doc(hidden)]\npub fn f() {}\n", {}), ["f"])

    def test_doc_hidden_items_in_modules_are_listed(self):
        text = "pub mod a;\n"
        modules = {"a": "#[doc(hidden)]\npub struct S;\n#[doc(hidden)]\npub mod __internal;\n",
                   "a::__internal": "pub fn g() {}\n"}
        self.assertEqual(cpa.api_surface(text, modules),
                         ["a", "a::S", "a::__internal", "a::__internal::g"])

    def test_doc_hidden_visible_item_with_unsupported_cfg_errors(self):
        with self.assertRaises(ValueError):
            cpa.api_surface("#[doc(hidden)]\n#[cfg(not(x))]\npub fn g() {}\n", {})

    def test_glob_reexport_in_public_surface_exits_2(self):
        with self.assertRaises(cpa.GlobReexportError) as cm:
            cpa.api_surface("pub use a::b::*;\n", {})
        self.assertIn("src/lib.rs:1", str(cm.exception))
        self.assertIn("explicitly", str(cm.exception))
        with self.assertRaises(cpa.GlobReexportError) as cm:
            cpa.api_surface("pub mod m;\n", {"m": "\n\npub use types::{A, *};\n"},
                            {"m": "src/m/mod.rs"})
        self.assertIn("src/m/mod.rs:3", str(cm.exception))

    def test_glob_reexport_in_private_or_hidden_places_is_ignored(self):
        text = ("mod p;\npub(crate) use a::*;\n#[cfg(test)]\npub use t::*;\n"
                "#[doc(hidden)]\npub mod __internal { pub use crate::x::*; }\n")
        self.assertEqual(cpa.api_surface(text, {"p": "pub use q::*;\n"}), [])

    def test_macro_export_in_private_module_is_listed_at_root(self):
        text = "mod a;\npub mod b {\n    #[macro_export]\n    macro_rules! n { () => {} }\n}\n"
        modules = {"a": "#[macro_export]\nmacro_rules! m { () => {} }\n"}
        self.assertEqual(cpa.api_surface(text, modules), ["b", "m!", "n!"])

    def test_macro_export_in_test_code_is_ignored(self):
        text = ("mod t;\nmod tests;\n#[cfg(test)]\nmod helpers;\n"
                "#[cfg(test)]\nmod x {\n    #[macro_export]\n    macro_rules! a { () => {} }\n}\n")
        macro_ = "#[macro_export]\nmacro_rules! m { () => {} }\n"
        modules = {"t::tests": macro_, "tests": macro_, "helpers": macro_,
                   "t": "mod tests;\n"}
        self.assertEqual(cpa.api_surface(text, modules), [])

    def test_pub_extern_crate_is_listed(self):
        text = "pub extern crate x;\npub extern crate y as z;\nextern crate w;\n"
        self.assertEqual(cpa.api_surface(text, {}), ["x", "z"])

    def test_crate_inner_cfg_attr_is_ignored(self):
        text = ("#![cfg_attr(\n    mermaidrs_api_check,\n"
                "    deny(unnameable_types),\n    allow(dead_code, unused_imports)\n)]\n"
                "pub use error::Error;\n")
        self.assertEqual(cpa.api_surface(text, {}), ["Error"])

    def test_unsupported_cfg_on_visible_item_still_errors_with_other_attrs(self):
        with self.assertRaises(ValueError):
            cpa.api_surface('#[doc = "x"]\n#[cfg(not(a))]\npub fn f() {}\n', {})

    def test_public_module_items_are_prefixed(self):
        text = "pub mod text;\n"
        modules = {"text": "pub use fonts::{FontSet, FontSetBuilder};\n"}
        self.assertEqual(cpa.api_surface(text, modules),
                         ["text", "text::FontSet", "text::FontSetBuilder"])

    def test_root_item_kinds(self):
        text = ("pub fn f() {}\npub const fn g() {}\npub struct S;\npub enum E { A }\n"
                "pub type T = u8;\npub const C: u8 = 1;\npub static ST: u8 = 1;\n"
                "pub trait Tr {}\npub async unsafe fn h() {}\n")
        self.assertEqual(cpa.api_surface(text, {}),
                         ["C", "E", "S", "ST", "T", "Tr", "f", "g", "h"])

    def test_use_tree_self_glob_and_underscore(self):
        text = "pub use a::{self, C as _, d::{self as e}};\n"
        self.assertEqual(cpa.api_surface(text, {}), ["a", "e"])
        self.assertEqual(cpa.parse_use_tree(" a::{b::*, c}"), ["a::b::*", "c"])

    def test_cfg_any_all_and_stacked(self):
        text = ('#[cfg(any(feature = "png", feature = "scene"))]\npub use usvg;\n'
                '#[cfg(all(feature = "a", feature = "b"))]\npub fn f() {}\n'
                '#[cfg(feature = "a")]\n#[cfg(feature = "b")]\npub fn g() {}\n')
        self.assertEqual(cpa.api_surface(text, {}),
                         ["f [feature=a+b]", "g [feature=a+b]", "usvg [feature=png|scene]"])

    def test_cfg_test_items_are_ignored(self):
        self.assertEqual(cpa.api_surface("#[cfg(test)]\npub fn f() {}\n", {}), [])

    def test_cfg_all_test_items_are_ignored(self):
        text = '#[cfg(all(test, feature = "png"))]\npub fn f() {}\n'
        self.assertEqual(cpa.api_surface(text, {}), [])

    def test_unsupported_cfg_is_an_error(self):
        with self.assertRaises(ValueError):
            cpa.api_surface('#[cfg(not(feature = "a"))]\npub fn f() {}\n', {})

    def test_feature_gated_module_propagates_to_children(self):
        text = '#[cfg(feature = "scene")]\npub mod scene;\n'
        modules = {"scene": "pub struct Scene;\n"}
        self.assertEqual(cpa.api_surface(text, modules),
                         ["scene [feature=scene]", "scene::Scene [feature=scene]"])

    def test_nested_and_inline_modules(self):
        text = "pub mod a;\npub mod b {\n    pub fn f() {}\n    mod hidden {\n        pub fn g() {}\n    }\n}\n"
        modules = {"a": "pub mod c;\n", "a::c": "pub fn h() {}\n"}
        self.assertEqual(cpa.api_surface(text, modules),
                         ["a", "a::c", "a::c::h", "b", "b::f"])

    def test_comments_and_strings_do_not_confuse(self):
        text = '// pub fn nope() {}\nconst S: &str = "pub fn nope2() {}";\npub fn yes() {}\n'
        self.assertEqual(cpa.api_surface(text, {}), ["yes"])

    def test_macro_export(self):
        text = "#[macro_export]\nmacro_rules! m { () => {} }\nmacro_rules! private { () => {} }\n"
        self.assertEqual(cpa.api_surface(text, {}), ["m!"])

    def test_missing_module_text_is_an_error(self):
        with self.assertRaises(ValueError):
            cpa.api_surface("pub mod gone;\n", {})


class CliTest(unittest.TestCase):
    def make_tree(self, d, expected):
        root = Path(d)
        (root / "src" / "text").mkdir(parents=True)
        (root / "scripts").mkdir()
        (root / "src" / "lib.rs").write_text("pub mod text;\npub fn render() {}\n")
        (root / "src" / "text" / "mod.rs").write_text("pub struct FontSet;\n")
        (root / "scripts" / "public_api.txt").write_text(expected)
        return root

    def run_main(self, root, *args):
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            code = cpa.main(["--root", str(root), *args])
        return code, out.getvalue()

    def test_match_exits_0(self):
        with tempfile.TemporaryDirectory() as d:
            root = self.make_tree(d, "render\ntext\ntext::FontSet\n")
            code, _ = self.run_main(root)
            self.assertEqual(code, 0)

    def test_mismatch_exits_1_and_prints_diff(self):
        with tempfile.TemporaryDirectory() as d:
            root = self.make_tree(d, "old\nrender\ntext\n")
            code, out = self.run_main(root)
            self.assertEqual(code, 1)
            self.assertIn("+text::FontSet", out)
            self.assertIn("-old", out)

    def test_update_rewrites_file(self):
        with tempfile.TemporaryDirectory() as d:
            root = self.make_tree(d, "stale\n")
            code, _ = self.run_main(root, "--update")
            self.assertEqual(code, 0)
            self.assertEqual((root / "scripts" / "public_api.txt").read_text(),
                             "render\ntext\ntext::FontSet\n")
            self.assertEqual(self.run_main(root)[0], 0)

    def test_missing_expected_file_exits_2(self):
        with tempfile.TemporaryDirectory() as d:
            root = self.make_tree(d, "")
            (root / "scripts" / "public_api.txt").unlink()
            self.assertEqual(self.run_main(root)[0], 2)

    def test_glob_reexport_exits_2_with_location(self):
        with tempfile.TemporaryDirectory() as d:
            root = self.make_tree(d, "")
            (root / "src" / "text" / "mod.rs").write_text("\npub use fonts::*;\n")
            out = io.StringIO()
            err = io.StringIO()
            with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
                code = cpa.main(["--root", str(root)])
            self.assertEqual(code, 2)
            self.assertIn("src/text/mod.rs:2", err.getvalue())

    def test_missing_module_file_exits_2(self):
        with tempfile.TemporaryDirectory() as d:
            root = self.make_tree(d, "")
            (root / "src" / "text" / "mod.rs").unlink()
            self.assertEqual(self.run_main(root)[0], 2)


if __name__ == "__main__":
    unittest.main()
