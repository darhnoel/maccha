import sys, unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import element_groups as eg

VECTORS = Path(__file__).resolve().parents[2] / "tests" / "element_groups_vectors.txt"


def load_vectors(path: Path = VECTORS) -> list[tuple[str, str, str]]:
    """`(name, input, stripped)` for every case of the shared vectors file."""
    cases, state, name, parts = [], None, "", {"in": [], "out": []}
    for line in path.read_text(encoding="utf-8").split("\n"):
        if line.startswith("@@ "):
            word = line[3:]
            if word == "stripped":
                state = "out"
            elif word == "end":
                cases.append((name, "\n".join(parts["in"]), "\n".join(parts["out"])))
                state = None
            else:
                name, parts, state = word, {"in": [], "out": []}, "in"
        elif state is not None:
            parts[state].append(line)
    return cases


WRAPPER = 'data-mmdr-kind="node"'


class StripTest(unittest.TestCase):
    def test_vectors_file_has_cases(self):
        self.assertGreaterEqual(len(load_vectors()), 10)

    def test_strip_matches_the_shared_vectors(self):
        for name, given, expected in load_vectors():
            with self.subTest(name):
                self.assertEqual(eg.strip(given), expected)

    def test_strip_removes_only_wrappers(self):
        svg = (
            f'<svg><g class="outer"><g id="w" {WRAPPER}><g class="inner"><rect/></g>'
            f'<g id="w2" data-mmdr-kind="label"><text>t</text></g></g></g></svg>'
        )
        self.assertEqual(
            eg.strip(svg),
            '<svg><g class="outer"><g class="inner"><rect/></g><text>t</text></g></svg>',
        )

    def test_bytes_outside_wrappers_are_identical(self):
        outside = '<svg  width="1">\n<defs><marker id="m"/></defs>\n'
        svg = f"{outside}<g {WRAPPER}><rect/></g>\n</svg>"
        self.assertEqual(eg.strip(svg), f"{outside}<rect/>\n</svg>")

    def test_strip_is_idempotent(self):
        for name, given, _ in load_vectors():
            with self.subTest(name):
                once = eg.strip(given)
                self.assertEqual(eg.strip(once), once)

    def test_strip_bytes_round_trips_non_utf8(self):
        raw = b"<g " + WRAPPER.encode() + b"><a/>\xff</g>"
        self.assertEqual(eg.strip_bytes(raw), b"<a/>\xff")


HOOK_VECTORS = VECTORS.with_name("css_hooks_vectors.txt")


class StripCssHooksTest(unittest.TestCase):
    def test_strip_css_hooks_vectors(self):
        cases = load_vectors(HOOK_VECTORS)
        self.assertGreaterEqual(len(cases), 8)
        for name, given, expected in cases:
            with self.subTest(name):
                self.assertEqual(eg.strip_css_hooks(given), expected)
                self.assertEqual(eg.strip_css_hooks(expected), expected)

    def test_strip_css_hooks_bytes_round_trips_non_utf8(self):
        self.assertEqual(eg.strip_css_hooks_bytes(b'<g class="a">\xff</g>'), b"<g>\xff</g>")

    def test_class_tokens_counts_every_token(self):
        svg = '<g class="node default"><rect class="node"/></g><text> class="x"</text>'
        self.assertEqual(eg.class_tokens(svg), {"node": 2, "default": 1})


if __name__ == "__main__":
    unittest.main()
