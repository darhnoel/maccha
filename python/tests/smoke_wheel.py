"""Smoke test run against an installed wheel by the release workflow.

Not a pytest module (the name does not start with ``test_``): it runs in a
fresh virtualenv that has only the wheel installed, so it uses nothing else.
"""

import mermaidrs

svg = mermaidrs.render_svg("flowchart LR; A-->B")
assert svg.startswith("<svg"), svg[:80]

png = mermaidrs.render_png("flowchart LR; A-->B", scale=1.0)
assert png.startswith(b"\x89PNG\r\n\x1a\n"), png[:8]

print(f"mermaidrs {mermaidrs.__version__}: svg {len(svg)} chars, png {len(png)} bytes")
