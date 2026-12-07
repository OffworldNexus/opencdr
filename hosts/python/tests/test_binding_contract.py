"""The Python binding's contract: result objects, the one usage exception, the key spelling, the types the binding
accepts, and the caps (SEC 2, SEC 3). Story expectations of the refusals are in the e2e table and the Rust tests."""

from __future__ import annotations

import pytest
from opencdr import Disarmed, Engine, Policy, Rejected, UsageError, disarm


def test_host_2_the_quickstart_returns_a_disarmed_object(
    engine: Engine, fixture
) -> None:
    result = engine.disarm(
        (fixture / "gray8.png").read_bytes(),
        Policy(kind="image", max_dimensions=(2048, 2048)),
    )
    assert isinstance(result, Disarmed)
    assert result.status == "disarmed"
    assert result.format == "webp"
    assert result.bytes.startswith(b"RIFF") and result.bytes[8:12] == b"WEBP"


def test_dx_1_a_policy_with_no_output_format_writes_webp(
    engine: Engine, fixture
) -> None:
    result = engine.disarm((fixture / "gray8.png").read_bytes(), Policy(kind="image"))
    assert isinstance(result, Disarmed)
    assert result.format == "webp"
    assert result.bytes.startswith(b"RIFF") and result.bytes[8:12] == b"WEBP"


def test_host_1_a_refusal_is_a_returned_object_not_an_exception(
    engine: Engine, fixture
) -> None:
    result = engine.disarm(
        (fixture / "gray8.png").read_bytes(),
        Policy(
            kind="image", output_format="png", max_dimensions=(8, 8), oversize="reject"
        ),
    )
    assert isinstance(result, Rejected)
    assert result.status == "rejected"
    assert result.code == "dimensions-exceeded"
    assert result.key == "max_dimensions"
    assert result.limit == (8, 8)
    assert "change:" in result.message


def test_host_1_camel_case_is_a_usage_error_with_a_hint_and_snake_valid_keys() -> None:
    with pytest.raises(UsageError) as caught:
        Policy(kind="image", maxDimensions=(16, 16))
    assert "did you mean max_dimensions" in str(caught.value)
    assert "max_dimensions" in caught.value.valid
    assert "maxDimensions" not in caught.value.valid


def test_host_1_a_non_text_name_is_a_usage_error() -> None:
    with pytest.raises(UsageError):
        Policy(kind="image", name=5)


def test_host_1_a_top_level_none_is_an_absent_key(engine: Engine, fixture) -> None:
    result = engine.disarm(
        (fixture / "gray8.png").read_bytes(),
        Policy(kind="image", output_format="png", max_dimensions=None),
    )
    assert isinstance(result, Disarmed)


def test_host_1_a_nested_none_is_a_null_the_parser_refuses() -> None:
    with pytest.raises(UsageError) as caught:
        Policy(kind="image", input_formats=["png", None])
    assert caught.value.key == "input_formats"


def test_sec_2_a_value_nested_twenty_thousand_deep_is_a_usage_error_not_a_crash() -> (
    None
):
    nested: list = []
    for _ in range(20_000):
        nested = [nested]
    with pytest.raises(UsageError) as caught:
        Policy(kind="image", input_formats=nested)
    assert "nested" in str(caught.value)


def test_sec_2_a_list_of_five_million_items_is_refused_without_conversion() -> None:
    with pytest.raises(UsageError) as caught:
        Policy(kind="image", input_formats=[0] * 5_000_000)
    assert "64 items" in str(caught.value)


def test_sec_2_a_text_over_the_cap_is_refused() -> None:
    with pytest.raises(UsageError):
        Policy(kind="image", background="#" + "f" * 5000)


def test_sec_3_an_oversized_input_is_refused_before_any_copy(
    engine: Engine, fixture
) -> None:
    result = engine.disarm(
        (fixture / "big.png").read_bytes(),
        Policy(kind="image", output_format="png", max_input_bytes="1KiB"),
    )
    assert isinstance(result, Rejected)
    assert result.code == "input-bytes-exceeded"


def test_host_1_a_str_is_a_type_error_and_bytes_like_inputs_agree(
    engine: Engine, fixture, png_policy
) -> None:
    data = (fixture / "gray8.png").read_bytes()
    with pytest.raises(TypeError):
        engine.disarm("not bytes", png_policy)  # type: ignore[arg-type]
    first = engine.disarm(data, png_policy)
    second = engine.disarm(bytearray(data), png_policy)
    third = engine.disarm(memoryview(data), png_policy)
    assert isinstance(first, Disarmed)
    assert first.bytes == second.bytes == third.bytes  # type: ignore[union-attr]


def test_host_1_the_convenience_call_gives_the_engine_result(
    engine: Engine, fixture, png_policy
) -> None:
    data = (fixture / "gray8.png").read_bytes()
    assert disarm(data, png_policy).bytes == engine.disarm(data, png_policy).bytes  # type: ignore[union-attr]
