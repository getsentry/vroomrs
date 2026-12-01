from pathlib import Path

import pytest

import vroomrs

FIXTURES = Path(__file__).parent.parent / "fixtures"


def test_profile_from_json_str():
    profile = vroomrs.profile_from_json_str(
        (FIXTURES / "sample/v1/valid_cocoa.json").read_text(), "cocoa"
    )

    assert profile.get_platform() == "cocoa"


def test_profile_compress_roundtrip():
    profile = vroomrs.profile_from_json_str(
        (FIXTURES / "sample/v1/valid_python.json").read_text()
    )

    decompressed = vroomrs.decompress_profile(profile.compress())

    assert decompressed.get_profile_id() == profile.get_profile_id()


def test_profile_chunk_from_json_str_and_version():
    chunk = vroomrs.profile_chunk_from_json_str_and_version(
        (FIXTURES / "sample/v2/valid_python.json").read_text(), "2"
    )

    assert isinstance(chunk, vroomrs.ProfileChunk)
    assert chunk.get_platform() == "python"


def test_invalid_json_raises_value_error():
    with pytest.raises(ValueError):
        vroomrs.profile_from_json_str("not json")
