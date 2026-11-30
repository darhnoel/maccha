"""Font selection for rendering."""

from __future__ import annotations

from dataclasses import dataclass, field
from typing import List, Union
import os

_Path = Union[str, "os.PathLike[str]"]


@dataclass(frozen=True)
class Fonts:
    """Which fonts to measure and draw text with.

    ``system`` includes the fonts installed on the machine. ``files`` and ``dirs``
    add font files and directories (searched recursively for ``.ttf``, ``.otf``,
    ``.ttc`` and ``.otc``); ``data`` adds fonts from their bytes. A path that does
    not exist raises ``ValueError``. The Noto Sans Khmer font bundled with
    mermaidrs is always included.

    ``Fonts(system=False)`` makes a render independent of the machine's fonts.
    """

    system: bool = True
    files: List[_Path] = field(default_factory=list)
    dirs: List[_Path] = field(default_factory=list)
    data: List[bytes] = field(default_factory=list)
