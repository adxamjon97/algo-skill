"""Where the time of a whole path goes: one table "step, time, share".

    steps = Steps()
    with steps("read the base"):
        ...
    steps.watch(module, "function")   # every call of module.function becomes a step, its code stays as it is
    print(steps.table())

A step inside another step is shown under it, its time is part of the outer one. Time that no step covers is the last
line, "not covered": if it is large, a step is missing. One thread; for async code only around awaits of one task.
"""

from __future__ import annotations

import functools
import time
from collections.abc import Callable, Iterator
from contextlib import contextmanager
from typing import Any


class Steps:
    def __init__(self, clock: Callable[[], float] = time.perf_counter) -> None:
        self.clock = clock
        self.started = clock()
        self.spent: dict[tuple[str, ...], list[float]] = {}  # path of names -> seconds of every call
        self.inside: tuple[str, ...] = ()

    @contextmanager
    def __call__(self, name: str) -> Iterator[None]:
        outer, self.inside = self.inside, (*self.inside, name)
        path = self.inside
        self.spent.setdefault(path, [])  # the order of the table is the order of the start
        begin = self.clock()
        try:
            yield
        finally:
            self.spent[path].append(self.clock() - begin)
            self.inside = outer

    def watch(self, owner: Any, function: str, name: str = "") -> None:
        original = getattr(owner, function)

        @functools.wraps(original)
        def timed(*args: Any, **kwargs: Any) -> Any:
            with self(name or function):
                return original(*args, **kwargs)

        setattr(owner, function, timed)

    def rows(self) -> list[tuple[int, str, int, float, float]]:
        """Depth, name, calls, seconds, share of the whole path from 0 to 1."""
        whole = max(self.clock() - self.started, 1e-9)
        covered = sum(sum(calls) for path, calls in self.spent.items() if len(path) == 1)
        found = [
            (len(path) - 1, path[-1], len(calls), sum(calls), sum(calls) / whole)
            for path, calls in sorted(self.spent.items(), key=lambda item: self._place(item[0]))
        ]
        return [*found, (0, "not covered", 1, whole - covered, (whole - covered) / whole)]

    def _place(self, path: tuple[str, ...]) -> list[int]:
        order = {known: i for i, known in enumerate(self.spent)}
        return [order[path[: n + 1]] for n in range(len(path))]

    def table(self) -> str:
        lines = [f"{'step':<40} {'calls':>6} {'ms':>10} {'share':>6}"]
        for depth, name, calls, seconds, share in self.rows():
            lines.append(f"{'  ' * depth + name:<40.40} {calls:>6} {seconds * 1000:>10.1f} {share:>6.0%}")
        return "\n".join(lines)
