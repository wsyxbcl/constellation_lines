from pathlib import Path


def repository_root() -> Path:
    return Path(__file__).resolve().parents[2]


def default_constellation_lines_path() -> Path:
    return repository_root() / "data" / "conslines.npy"
