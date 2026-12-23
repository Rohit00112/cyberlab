from pathlib import Path

from scripts.seed_challenges import DEFAULT_DIR, _load_specs, challenges_root


def test_repository_layout():
    assert challenges_root(Path("/r/legacy/api/scripts/s.py")) == Path("/r/challenges")


def test_container_layout():
    assert challenges_root(Path("/app/scripts/s.py")) == Path("/challenges")


def test_default_directory_has_the_catalogue():
    assert len(_load_specs(DEFAULT_DIR)) == 21
