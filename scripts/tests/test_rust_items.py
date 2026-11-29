import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import rust_items as ri


def keys(text):
    return [i.key for i in ri.top_level_items(text)]


def spans(text):
    return [(i.key, i.start, i.end) for i in ri.top_level_items(text)]


class CodeMaskTest(unittest.TestCase):
    def test_length_and_newlines_are_kept(self):
        text = 'let s = "a\nb"; // c\n/* d\n e */ x\n'
        masked = ri.code_mask(text)
        self.assertEqual(len(masked), len(text))
        self.assertEqual([i for i, c in enumerate(masked) if c == "\n"],
                         [i for i, c in enumerate(text) if c == "\n"])
        self.assertEqual(masked.split(), ["let", "s", "=", ";", "x"])

    def test_nested_block_comment_is_masked(self):
        self.assertEqual(ri.code_mask("/* a /* { */ } */x").strip(), "x")

    def test_escaped_quote_in_string(self):
        self.assertEqual(ri.code_mask(r'"\"{" x').strip(), "x")

    def test_byte_string_and_byte_char(self):
        self.assertEqual(ri.code_mask("b\"{\" b'{' x").strip(), "x")

    def test_raw_strings_with_hashes(self):
        self.assertEqual(ri.code_mask('r##"a "# { "## x').strip(), "x")
        self.assertEqual(ri.code_mask('br"{" x').strip(), "x")

    def test_identifier_ending_in_r_is_not_a_raw_string(self):
        self.assertEqual(ri.code_mask('bar"{"').strip(), "bar")

    def test_lifetimes_are_kept(self):
        text = "fn f<'a, 'static>(x: &'a str) {}"
        self.assertEqual(ri.code_mask(text), text)

    def test_char_escapes(self):
        self.assertEqual(ri.code_mask(r"'\'' '\\' '\u{7b}' '\x7b' '中' x").strip(), "x")

    def test_loop_label_is_kept(self):
        text = "'outer: loop { break 'outer; }"
        self.assertEqual(ri.code_mask(text), text)

    def test_unterminated_string_is_an_error(self):
        with self.assertRaises(ValueError):
            ri.code_mask('"abc')


class TopLevelItemsTest(unittest.TestCase):
    def test_lifetimes_kept_and_char_braces_masked(self):
        items = ri.top_level_items("fn f<'a>(x: &'a str) -> char {\n    '{'\n}\nfn g() {}\n")
        self.assertEqual([(i.key, i.start, i.end) for i in items], [("fn f", 1, 3), ("fn g", 4, 4)])

    def test_raw_string_with_braces_does_not_unbalance(self):
        items = ri.top_level_items('const S: &str = r#"{"#;\nfn g() {}\n')
        self.assertEqual([i.key for i in items], ["const S", "fn g"])

    def test_docs_and_attributes_attach_to_item(self):
        (item,) = ri.top_level_items("/// doc\n#[inline]\npub(super) fn h() {}\n")
        self.assertEqual((item.key, item.start), ("fn h", 1))

    def test_impl_keys_distinguish_trait_impls(self):
        keys = [i.key for i in ri.top_level_items("impl A {}\nimpl Ord for A {}\nimpl A {}\n")]
        self.assertEqual(keys, ["impl A", "impl Ord for A", "impl A#2"])

    def test_test_module_items_are_dedented_and_prefixed(self):
        (m,) = ri.top_level_items("#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn t() {}\n}\n")
        self.assertEqual([(i.key, i.text) for i in ri.test_module_items(m)], [("tests::use#1", "use super::*;\n"), ("tests::fn t", "#[test]\nfn t() {}\n")])

    def test_item_text_and_blank_lines_between_items(self):
        items = ri.top_level_items("use a::b;\n\n// lead\n\nfn f() {\n    1\n}\n\n\nstruct S;\n")
        self.assertEqual([(i.key, i.start, i.end) for i in items],
                         [("use#1", 1, 1), ("fn f", 3, 7), ("struct S", 10, 10)])
        self.assertEqual(items[1].text, "// lead\n\nfn f() {\n    1\n}\n")

    def test_declaration_keywords(self):
        text = (
            "pub(in crate::layout) const fn a() {}\n"
            "pub(crate) async unsafe fn b() {}\n"
            "static mut C: u8 = 0;\n"
            "pub type D<'a> = &'a str;\n"
            "pub(super) struct E(u8);\n"
            "enum F { X, Y }\n"
            "trait G {}\n"
            "unsafe impl Send for E {}\n"
            "mod h;\n"
            "pub mod i { fn j() {} }\n"
            "macro_rules! k {\n    () => {};\n}\n"
            "extern \"C\" fn l() {}\n"
        )
        self.assertEqual(keys(text), [
            "fn a", "fn b", "static C", "type D", "struct E", "enum F", "trait G",
            "impl Send for E", "mod h", "mod i", "macro_rules! k", "fn l",
        ])

    def test_impl_header_whitespace_is_collapsed(self):
        text = "impl<'a, T> Trait<T>\n    for Foo<'a>\nwhere\n    T: Copy,\n{\n    fn x() {}\n}\n"
        self.assertEqual(spans(text), [("impl<'a, T> Trait<T> for Foo<'a> where T: Copy,", 1, 7)])

    def test_const_with_struct_literal_ends_at_semicolon(self):
        text = "const X: P = P {\n    a: 1,\n};\nfn g() {}\n"
        self.assertEqual(spans(text), [("const X", 1, 3), ("fn g", 4, 4)])

    def test_semicolon_inside_brackets_does_not_end_item(self):
        text = "fn f() -> [u8; 2] {\n    [0; 2]\n}\nconst A: [u8; 2] = [0; 2];\n"
        self.assertEqual(spans(text), [("fn f", 1, 3), ("const A", 4, 4)])

    def test_inner_attributes_and_inner_docs(self):
        text = "#![allow(dead_code)]\n\n//! Module doc.\n//! More.\n\nuse x::y;\n"
        self.assertEqual(spans(text), [("#!inner", 1, 1), ("#!inner#2", 3, 4), ("use#1", 6, 6)])

    def test_multiline_attribute_attaches(self):
        text = "#[cfg_attr(\n    test,\n    derive(Debug)\n)]\nstruct S {\n    a: u8,\n}\n"
        self.assertEqual(spans(text), [("struct S", 1, 7)])

    def test_cfg_use_line_is_a_use_item(self):
        text = "#[cfg(debug_assertions)]\nuse a::b;\nuse c::{d, e};\n"
        self.assertEqual(spans(text), [("use#1", 1, 2), ("use#2", 3, 3)])

    def test_macro_invocation_item(self):
        text = "thread_local! {\n    static X: u8 = 0;\n}\nfn g() {}\n"
        self.assertEqual(spans(text), [("thread_local!", 1, 3), ("fn g", 4, 4)])

    def test_braces_in_comments_do_not_count(self):
        text = "fn f() {\n    // }\n    /* } */\n    let c = '}';\n}\nfn g() {}\n"
        self.assertEqual(spans(text), [("fn f", 1, 5), ("fn g", 6, 6)])

    def test_trailing_comment_is_kept_as_an_item(self):
        text = "fn f() {}\n\n// end\n"
        self.assertEqual(spans(text), [("fn f", 1, 1), ("//trailing", 3, 3)])

    def test_trailing_comment_on_closing_line_belongs_to_item(self):
        self.assertEqual(spans("fn f() {\n} // done\nfn g() {}\n"), [("fn f", 1, 2), ("fn g", 3, 3)])

    def test_declaration_header_span(self):
        text = "/// d\n#[inline]\npub(super) fn a<T>(\n    x: T,\n) -> u8 {\n    1\n}\n"
        start, end = ri.declaration_header(text)
        self.assertEqual(text[start:end], "pub(super) fn a<T>(\n    x: T,\n) -> u8 ")
        text = "type P<T> = (T, [u8; 2]);\n"
        start, end = ri.declaration_header(text)
        self.assertEqual(text[start:end], "type P<T> = (T, [u8; 2])")
        self.assertIsNone(ri.declaration_header("thread_local! { static X: u8 = 1; }\n"))

    def test_unbalanced_is_an_error(self):
        with self.assertRaises(ValueError):
            ri.top_level_items("fn f() {\n")
        with self.assertRaises(ValueError):
            ri.top_level_items("fn f() {}\n}\n")

    def test_two_items_on_one_line_is_an_error(self):
        with self.assertRaises(ValueError):
            ri.top_level_items("fn f() {} fn g() {}\n")

    def test_test_module_keeps_string_continuation_lines(self):
        text = (
            "#[cfg(test)]\nmod tests {\n    #[test]\n    fn t() {\n"
            "        let s = \"a\n    b\";\n    }\n}\n"
        )
        (m,) = ri.top_level_items(text)
        (t,) = ri.test_module_items(m)
        self.assertEqual(t.key, "tests::fn t")
        self.assertEqual(t.text, "#[test]\nfn t() {\n    let s = \"a\n    b\";\n}\n")
        self.assertEqual((t.start, t.end), (3, 7))

    def test_test_module_items_line_numbers_are_file_lines(self):
        text = "fn a() {}\n#[cfg(test)]\nmod tests {\n    use super::*;\n\n    #[test]\n    fn t() {}\n}\n"
        m = ri.top_level_items(text)[1]
        self.assertEqual([(i.key, i.start, i.end) for i in ri.test_module_items(m)],
                         [("tests::use#1", 4, 4), ("tests::fn t", 6, 7)])


if __name__ == "__main__":
    unittest.main()
