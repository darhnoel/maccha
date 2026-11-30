"""Type stub for the native module (crates/mermaidrs-py).

Private: use the functions re-exported from `mermaidrs`. The tuples mirror what
`mermaidrs._api` builds and reads.
"""

from typing import List, Optional, Tuple

__version__: str

# (system, files, dirs, data)
_FontsSpec = Tuple[bool, List[str], List[str], List[bytes]]
# (script, text) per run no font covers
_Warnings = List[Tuple[str, str]]

def _render_svg(
    src: str,
    theme: Optional[str],
    config_json: Optional[str],
    fonts: Optional[_FontsSpec],
    strict_fonts: bool,
) -> Tuple[str, _Warnings]: ...
def _render_png(
    src: str,
    theme: Optional[str],
    config_json: Optional[str],
    fonts: Optional[_FontsSpec],
    strict_fonts: bool,
    scale: float,
    background: Optional[str],
) -> Tuple[bytes, _Warnings]: ...
# Present only in builds with the `test-hooks` cargo feature.
def _debug_panic() -> None: ...
def _debug_fontset_builds() -> int: ...
