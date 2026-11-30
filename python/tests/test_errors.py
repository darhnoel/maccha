import pickle

import pytest

import mermaidrs
from mermaidrs import MermaidSyntaxError, MissingGlyphWarning, RenderError, render_png, render_svg

BROKEN = "flowchart LR\n  A[こんにちは] --> B\n  C[[ --> \n"


def test_class_hierarchy():
    assert issubclass(MermaidSyntaxError, ValueError)
    assert issubclass(RenderError, Exception)
    assert not issubclass(RenderError, ValueError)
    assert issubclass(MissingGlyphWarning, UserWarning)


def test_syntax_error_has_line_and_col():
    src = "flowchart LR\n  A[こんにちは] --> B\n  --> [世界]\n"
    with pytest.raises(MermaidSyntaxError) as info:
        render_svg(src)
    e = info.value
    assert isinstance(e, ValueError)
    assert e.line == 3
    assert isinstance(e.col, int) and e.col >= 0
    assert e.message and e.message in str(e)
    with pytest.raises(MermaidSyntaxError) as info:
        render_png(src)
    assert info.value.line == 3


def test_syntax_error_without_column_has_col_zero():
    # An unclosed subgraph reports only the line it was opened on.
    with pytest.raises(MermaidSyntaxError) as info:
        render_svg("flowchart LR\n  subgraph S\n    A --> B\n")
    assert info.value.line == 2
    assert info.value.col == 0


def test_syntax_error_pickles():
    e = MermaidSyntaxError(3, 5, "boom")
    e2 = pickle.loads(pickle.dumps(e))
    assert (e2.line, e2.col, e2.message) == (3, 5, "boom")


def test_garbage_input_is_a_syntax_error():
    with pytest.raises(MermaidSyntaxError):
        render_svg("this is not a diagram")


def test_rust_panic_becomes_render_error():
    native = mermaidrs._mermaidrs
    if not hasattr(native, "_debug_panic"):
        pytest.skip("built without the test-hooks feature: maturin develop --features test-hooks")
    with pytest.raises(RenderError, match="panic"):
        native._debug_panic()
    # the interpreter and the renderer carry on
    assert render_svg("flowchart LR\n  A --> B\n").startswith("<svg")
