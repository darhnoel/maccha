import json
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import check_fn_sizes as cfs


def body(n):
    """`n` statement lines."""
    return "".join("    let _x = 1;\n" for _ in range(n))


def func(name, n, indent="", pre=""):
    """A fn of exactly n + 2 lines (signature, n statements, closing brace) plus `pre` lines."""
    lines = (pre + f"fn {name}() {{\n" + body(n) + "}\n").splitlines(keepends=True)
    return "".join(indent + ln if ln.strip() else ln for ln in lines)


class FnSizesTest(unittest.TestCase):
    def test_module_level_fn_counts_signature_to_closing_brace(self):
        self.assertEqual(cfs.fn_sizes(func("a", 3)), {"a": 5})

    def test_attribute_and_doc_lines_are_counted(self):
        pre = "/// Doc one.\n/// Doc two.\n#[allow(clippy::too_many_arguments)]\n"
        self.assertEqual(cfs.fn_sizes(func("a", 3, pre=pre)), {"a": 8})

    def test_multiline_attribute_is_counted(self):
        pre = "#[allow(\n    clippy::too_many_arguments,\n)]\n"
        self.assertEqual(cfs.fn_sizes(func("a", 1, pre=pre)), {"a": 6})

    def test_detached_comment_is_not_counted(self):
        text = "// section\n\n" + func("a", 1)
        self.assertEqual(cfs.fn_sizes(text), {"a": 3})

    def test_impl_methods_are_qualified_by_type(self):
        text = "impl Foo {\n" + func("m", 2, indent="    ") + "}\n"
        self.assertEqual(cfs.fn_sizes(text), {"Foo::m": 4})

    def test_trait_impl_and_generics(self):
        text = "impl<T: Clone> Show for Foo<T> {\n" + func("m", 2, indent="    ") + "}\n"
        self.assertEqual(cfs.fn_sizes(text), {"Show for Foo<T>::m": 4})

    def test_nested_fn_is_counted_separately(self):
        inner = func("helper", 40, indent="    ")
        text = "fn outer() {\n    let a = 1;\n" + inner + "    helper();\n}\n"
        sizes = cfs.fn_sizes(text)
        self.assertEqual(sizes["outer::helper"], 42)
        self.assertEqual(sizes["outer"], 42 + 4)

    def test_nested_fn_attributes_are_counted_but_not_code_above(self):
        inner = func("helper", 1, indent="    ", pre="    #[inline]\n")
        text = "fn outer() {\n    let a = 1;\n" + inner + "}\n"
        self.assertEqual(cfs.fn_sizes(text)["outer::helper"], 4)

    def test_fn_inside_mod_is_qualified(self):
        text = "mod inner {\n" + func("f", 1, indent="    ") + "}\n"
        self.assertEqual(cfs.fn_sizes(text), {"inner::f": 3})

    def test_test_modules_are_skipped(self):
        text = (
            func("real", 1)
            + "#[cfg(test)]\nmod tests {\n    use super::*;\n"
            + func("big_test", 300, indent="    ")
            + "}\n"
        )
        self.assertEqual(cfs.fn_sizes(text), {"real": 3})

    def test_test_fn_and_nested_test_fn_are_skipped(self):
        text = "#[test]\n" + func("t", 300) + "fn real() {\n" + "    #[cfg(test)]\n" + func("h", 300, indent="    ") + "}\n"
        self.assertEqual(cfs.fn_sizes(text), {"real": 305})

    def test_cfg_not_test_is_not_a_test_module(self):
        text = "#[cfg(not(test))]\n" + func("a", 1)
        self.assertEqual(cfs.fn_sizes(text), {"a": 4})

    def test_duplicate_names_are_suffixed(self):
        text = "#[cfg(unix)]\n" + func("a", 1) + "#[cfg(windows)]\n" + func("a", 2)
        self.assertEqual(cfs.fn_sizes(text), {"a": 4, "a#2": 5})

    def test_braces_in_strings_and_comments_do_not_confuse_the_count(self):
        text = 'fn a() {\n    let s = "}}}";\n    // {{{\n}\n'
        self.assertEqual(cfs.fn_sizes(text), {"a": 4})

    def test_bodiless_trait_fn_is_ignored(self):
        text = "trait T {\n    fn m(&self);\n}\n"
        self.assertEqual(cfs.fn_sizes(text), {})

    def test_fn_in_macro_rules_body_is_counted(self):
        text = "macro_rules! m {\n    () => {\n" + func("big", 250, indent="        ") + "    };\n}\n"
        self.assertEqual(cfs.fn_sizes(text), {"m::big": 252})

    def test_fn_in_macro_invocation_item_is_counted(self):
        text = (
            "thread_local! {\n    static X: u8 = {\n"
            + func("big", 250, indent="        ")
            + "        1\n    };\n}\n"
        )
        self.assertEqual(cfs.fn_sizes(text), {"thread_local!::big": 252})

    def test_fn_in_const_initializer_is_counted(self):
        text = "const X: u8 = {\n" + func("big", 250, indent="    ") + "    1\n};\n"
        self.assertEqual(cfs.fn_sizes(text), {"X::big": 252})

    def test_fn_in_static_and_in_impl_const_is_counted(self):
        text = "static S: u8 = {\n" + func("a", 1, indent="    ") + "    1\n};\n"
        text += "impl Foo {\n    const C: u8 = {\n" + func("b", 2, indent="        ") + "        1\n    };\n}\n"
        self.assertEqual(cfs.fn_sizes(text), {"S::a": 3, "Foo::C::b": 4})

    def test_test_attribute_on_macro_item_skips_its_fns(self):
        text = "#[cfg(test)]\nmacro_rules! m {\n    () => {\n" + func("big", 250, indent="        ") + "    };\n}\n"
        self.assertEqual(cfs.fn_sizes(text), {})

    def test_extern_block_declarations_are_accounted_for(self):
        text = 'extern "C" {\n    fn ffi(x: i32);\n}\n' + func("a", 1)
        self.assertEqual(cfs.fn_sizes(text), {"a": 3})

    def test_cross_check_fires_on_a_construct_the_walker_misses(self):
        text = func("a", 1) + func("b", 1)
        with mock.patch.object(cfs, "_walk_item", lambda item, prefix, out: None):
            with self.assertRaisesRegex(ValueError, "unaccounted fn"):
                cfs.fn_sizes(text)

    def test_unaccounted_fn_exits_2(self):
        with tempfile.TemporaryDirectory() as d:
            make_tree(d, {"src/a.rs": func("a", 1)})
            with mock.patch.object(cfs, "ROOT", Path(d)), mock.patch.object(
                cfs, "_walk_item", lambda item, prefix, out: None
            ):
                budget = Path(d, "b.json")
                budget.write_text('{"limit": 200, "exceptions": {}}')
                with mock.patch.object(cfs, "BUDGET_PATH", budget):
                    self.assertEqual(cfs.main([]), 2)


def make_tree(root, files):
    for rel, text in files.items():
        p = Path(root, rel)
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(text)


class CheckTest(unittest.TestCase):
    def run_check(self, files, exceptions=None):
        with tempfile.TemporaryDirectory() as d:
            make_tree(d, files)
            return cfs.check(Path(d), {"limit": 200, "exceptions": exceptions or {}})

    def test_function_exactly_at_the_limit_passes(self):
        self.assertEqual(self.run_check({"src/a.rs": func("f", 198)}), [])

    def test_function_one_over_the_limit_fails(self):
        self.assertEqual(
            self.run_check({"src/a.rs": func("f", 199)}),
            ["src/a.rs::f: 201 lines > limit 200"],
        )

    def test_nested_fn_over_the_limit_fails(self):
        text = "fn outer() {\n" + func("inner", 250, indent="    ") + "}\n"
        errors = self.run_check({"src/a.rs": text}, {"src/a.rs::outer": 260})
        self.assertEqual(errors, ["src/a.rs::outer::inner: 252 lines > limit 200"])

    def test_test_files_and_directories_are_skipped(self):
        big = func("f", 300)
        files = {"src/tests.rs": big, "src/layout/tests/mod.rs": big, "src/layout/tests/x.rs": big}
        self.assertEqual(self.run_check(files), [])

    def test_budgeted_fn_cannot_grow(self):
        errors = self.run_check({"src/a.rs": func("f", 299)}, {"src/a.rs::f": 300})
        self.assertEqual(errors, ["src/a.rs::f: 301 lines > budget 300"])

    def test_budgeted_fn_may_shrink(self):
        self.assertEqual(self.run_check({"src/a.rs": func("f", 250)}, {"src/a.rs::f": 300}), [])

    def test_missing_budget_entry_is_reported(self):
        errors = self.run_check({"src/a.rs": func("f", 1)}, {"src/a.rs::gone": 300})
        self.assertEqual(errors, ["src/a.rs::gone: in budget but missing; run --update"])


class UpdateTest(unittest.TestCase):
    def update(self, files, exceptions):
        with tempfile.TemporaryDirectory() as d:
            make_tree(d, files)
            budget = {"limit": 200, "exceptions": exceptions}
            return cfs.updated(Path(d), budget), cfs.refused(Path(d), budget)

    def test_lowers_to_current_size(self):
        new, refused = self.update({"src/a.rs": func("f", 248)}, {"src/a.rs::f": 300})
        self.assertEqual(new["exceptions"], {"src/a.rs::f": 250})
        self.assertEqual(refused, [])

    def test_never_raises_an_entry(self):
        new, refused = self.update({"src/a.rs": func("f", 348)}, {"src/a.rs::f": 300})
        self.assertEqual(new["exceptions"], {"src/a.rs::f": 300})
        self.assertEqual(refused, ["refused to raise src/a.rs::f: 300 -> 350"])

    def test_never_adds_an_entry(self):
        new, refused = self.update({"src/a.rs": func("f", 298)}, {})
        self.assertEqual(new["exceptions"], {})
        self.assertEqual(refused, ["refused to add src/a.rs::f: 300 lines > limit 200"])

    def test_drops_resolved_and_missing_entries(self):
        new, _ = self.update(
            {"src/a.rs": func("f", 100)}, {"src/a.rs::f": 300, "src/a.rs::gone": 250}
        )
        self.assertEqual(new["exceptions"], {})


class RepoTest(unittest.TestCase):
    def test_budget_file_shape(self):
        budget = json.loads(cfs.BUDGET_PATH.read_text())
        self.assertEqual(budget["limit"], 200)
        self.assertIsInstance(budget["exceptions"], dict)

    def test_budget_has_no_exceptions(self):
        # M2.5 Part E emptied the budget: every fn is <= the limit, and the
        # shrink-only rule means no exception may ever be added back.
        budget = json.loads(cfs.BUDGET_PATH.read_text())
        self.assertEqual(budget["exceptions"], {})
        self.assertEqual(budget["limit"], 200)

    def test_repository_passes_its_own_budget(self):
        budget = json.loads(cfs.BUDGET_PATH.read_text())
        self.assertEqual(cfs.check(cfs.ROOT, budget), [])


if __name__ == "__main__":
    unittest.main()
