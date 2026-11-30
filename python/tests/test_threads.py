import threading
from concurrent.futures import ThreadPoolExecutor

from mermaidrs import render_svg

MEDIUM = "flowchart TD\n" + "".join(f"  N{i} --> N{i + 1}\n" for i in range(40))


def big_flowchart(nodes):
    """A binary tree: slow enough to time (about a second), not quadratic."""
    lines = ["flowchart TD"]
    for i in range(1, nodes):
        lines.append(f"  N{i // 2}[Node {i // 2}] --> N{i}[Node {i}]")
    return "\n".join(lines) + "\n"


def test_parallel_renders_match_and_release_the_gil():
    expected = render_svg(MEDIUM)
    with ThreadPoolExecutor(max_workers=8) as pool:
        results = list(pool.map(lambda _: render_svg(MEDIUM), range(8)))
    assert all(r == expected for r in results)

    src = big_flowchart(200)
    counter = 0
    stop = threading.Event()

    def count():
        nonlocal counter
        while not stop.is_set():
            counter += 1

    t = threading.Thread(target=count)
    t.start()
    try:
        while counter == 0:  # let the counter thread start
            pass
        before = counter
        render_svg(src)
        advanced = counter - before
    finally:
        stop.set()
        t.join()
    assert advanced >= 10, f"counter advanced {advanced} times during render: GIL held?"
