import json
import logging
import typing as t
from pathlib import Path

from .util import write_if_changed

log = logging.getLogger(__name__)


class Cache:
    """
    >>> import tempfile
    >>> tmp = tempfile.NamedTemporaryFile(suffix=".json")

    >>> cache = Cache(Path(tmp.name))
    >>> cache.get("key")
    >>> cache.set("key", "foo")
    >>> cache.get("key")
    'foo'
    >>> cache.get_or_set("key", lambda: "bar")
    'foo'
    >>> cache.clear()
    >>> cache.get_or_set("key", lambda: "bar")
    'bar'
    >>> cache.save()

    >>> cache2 = Cache(Path(tmp.name))
    >>> cache2.get("key")
    'bar'
    """
    def __init__(self, path: Path):
        self.path = path
        self.storage: dict[str, t.Any] = {}

        if self.path.exists():
            try:
                self.storage = json.loads(self.path.read_text())
            except (OSError, json.JSONDecodeError):
                log.warning("Failed to load cache, starting fresh")
                self.storage = {}

    def save(self) -> None:
        try:
            write_if_changed(
                self.path, json.dumps(self.storage, indent=4, ensure_ascii=False)
            )
        except (OSError, TypeError) as e:
            log.error(f"Failed to save cache: {e}")

    def get(self, key: str) -> t.Any | None:
        return self.storage.get(key)

    def get_or_set(self, key: str, func: t.Callable[[], t.Any]) -> t.Any:
        if key in self.storage:
            return self.storage[key]
        else:
            log.debug(f"Cache miss for key: {key}, computing value")
            value = func()
            self.storage[key] = value
            return value

    def set(self, key: str, value: t.Any) -> None:
        self.storage[key] = value

    def clear(self) -> None:
        self.storage.clear()
