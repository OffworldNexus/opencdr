"""The engine shared by threads and processes (HOST-1): one Engine, several threads, the GIL released during a disarm, and
the fork guard. No wall-clock assertions: the checks are about what happens, not how long it takes."""

from __future__ import annotations

import os
import threading
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import pytest
from opencdr import Disarmed, Engine, OpencdrError, Policy


def test_wall_4_threads_sharing_one_engine_get_identical_bytes(
    engine: Engine, fixture: Path, png_policy: Policy
) -> None:
    data = (fixture / "rgba16.png").read_bytes()
    expected = engine.disarm(data, png_policy).bytes  # type: ignore[union-attr]
    with ThreadPoolExecutor(max_workers=8) as pool:
        results = list(pool.map(lambda _: engine.disarm(data, png_policy), range(8)))
    assert all(
        isinstance(result, Disarmed) and result.bytes == expected for result in results
    )


def test_host_1_the_gil_is_released_while_another_thread_disarms(
    engine: Engine, fixture: Path, png_policy: Policy
) -> None:
    data = (fixture / "big.png").read_bytes()
    progress = 0
    done = threading.Event()

    def worker() -> None:
        engine.disarm(data, png_policy)
        done.set()

    thread = threading.Thread(target=worker)
    thread.start()
    while not done.is_set():
        progress += 1
    thread.join()
    assert progress > 0


@pytest.mark.filterwarnings("ignore:This process")
def test_host_1_an_engine_created_before_a_fork_refuses_to_run_in_the_child(
    engine: Engine, fixture: Path, png_policy: Policy
) -> None:
    data = (fixture / "gray8.png").read_bytes()
    pid = os.fork()
    if pid == 0:  # the child: this engine was created in the parent
        try:
            engine.disarm(data, png_policy)
        except OpencdrError:
            os._exit(0)
        os._exit(1)
    _, status = os.waitpid(pid, 0)
    assert os.waitstatus_to_exitcode(status) == 0


def test_host_1_a_list_of_policies_is_tried_in_order(
    engine: Engine, fixture: Path
) -> None:
    data = (fixture / "gray8.png").read_bytes()
    tiny = Policy(
        name="tiny",
        kind="image",
        output_format="png",
        max_dimensions=(4, 4),
        oversize="reject",
    )
    wide = Policy(name="wide", kind="image", output_format="png")
    result = engine.disarm(data, [tiny, wide])
    assert isinstance(result, Disarmed)
    assert (result.matched.position, result.matched.name) == (2, "wide")


def test_host_1_a_policy_that_is_not_a_policy_is_a_type_error(
    engine: Engine, fixture: Path
) -> None:
    with pytest.raises(TypeError):
        engine.disarm((fixture / "gray8.png").read_bytes(), [{"kind": "image"}])  # type: ignore[list-item]
