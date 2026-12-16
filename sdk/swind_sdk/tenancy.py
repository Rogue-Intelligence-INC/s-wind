"""API keys → tenants (SHA-256 only). Pattern aligned with inf-vein valhalla_server.tenancy."""
from __future__ import annotations

import hashlib
import hmac
import math
import os
import re
import secrets
import sqlite3
import threading
import time
from dataclasses import dataclass
from pathlib import Path

TENANT_RE = re.compile(r"^[a-z0-9][a-z0-9_-]{0,63}$")
KEY_PREFIX = "swd_"

_SCHEMA = """
CREATE TABLE IF NOT EXISTS keys (
    key_hash TEXT PRIMARY KEY, tenant TEXT NOT NULL, label TEXT DEFAULT '',
    active INTEGER NOT NULL DEFAULT 1,
    quota_requests INTEGER, quota_tokens INTEGER,
    rate_per_min REAL, burst INTEGER,
    created REAL NOT NULL);
CREATE INDEX IF NOT EXISTS keys_tenant ON keys(tenant);
CREATE TABLE IF NOT EXISTS usage (
    key_hash TEXT PRIMARY KEY, requests INTEGER NOT NULL DEFAULT 0,
    tokens INTEGER NOT NULL DEFAULT 0, updated REAL);
"""


def hash_key(key: str) -> str:
    return hashlib.sha256(key.encode("utf-8")).hexdigest()


def default_db() -> Path:
    override = os.environ.get("SWIND_TENANCY_DB")
    if override:
        return Path(override)
    home = Path.home() / ".swind"
    home.mkdir(parents=True, exist_ok=True)
    return home / "tenancy.db"


def estimate_tokens(text: str) -> int:
    return int(math.ceil(len(text or "") / 4.0))


class KeyStore:
    def __init__(self, db_path: Path | str):
        self.path = Path(db_path)
        if str(db_path) != ":memory:":
            self.path.parent.mkdir(parents=True, exist_ok=True)
        self._lock = threading.RLock()
        self._db = sqlite3.connect(str(db_path), check_same_thread=False, isolation_level=None)
        self._db.row_factory = sqlite3.Row
        with self._lock:
            if str(db_path) != ":memory:":
                self._db.execute("PRAGMA journal_mode=WAL")
            self._db.executescript(_SCHEMA)

    def _q(self, sql: str, args=()):
        with self._lock:
            return self._db.execute(sql, args).fetchall()

    def add_key(
        self,
        tenant: str,
        label: str = "",
        quota_requests: int | None = None,
        quota_tokens: int | None = None,
        rate_per_min: float | None = None,
        burst: int | None = None,
        key: str | None = None,
    ) -> str:
        if not isinstance(tenant, str) or not TENANT_RE.match(tenant):
            raise ValueError(f"invalid tenant id {tenant!r}")
        key = key or (KEY_PREFIX + secrets.token_urlsafe(24))
        self._q(
            "INSERT INTO keys(key_hash, tenant, label, active, quota_requests, quota_tokens, "
            "rate_per_min, burst, created) VALUES (?,?,?,?,?,?,?,?,?)",
            (hash_key(key), tenant, label, 1, quota_requests, quota_tokens, rate_per_min, burst, time.time()),
        )
        return key

    def list_keys(self) -> list[dict]:
        rows = self._q(
            "SELECT key_hash, tenant, label, active, quota_requests, created FROM keys ORDER BY created DESC"
        )
        return [
            {
                "key_hash_prefix": r["key_hash"][:12],
                "tenant": r["tenant"],
                "label": r["label"],
                "active": bool(r["active"]),
                "quota_requests": r["quota_requests"],
                "created": r["created"],
            }
            for r in rows
        ]

    def revoke(self, prefix: str) -> int:
        if not prefix or len(prefix) < 8:
            raise ValueError("revoke requires key hash prefix (>=8 chars)")
        with self._lock:
            cur = self._db.execute(
                "UPDATE keys SET active=0 WHERE active=1 AND key_hash LIKE ?",
                (prefix + "%",),
            )
            return cur.rowcount

    def lookup(self, key: str) -> sqlite3.Row | None:
        rows = self._q("SELECT * FROM keys WHERE key_hash=? AND active=1", (hash_key(key),))
        return rows[0] if rows else None

    def charge(self, key_hash: str, tokens: int = 0) -> None:
        with self._lock:
            self._db.execute(
                "INSERT INTO usage(key_hash, requests, tokens, updated) VALUES (?,?,?,?) "
                "ON CONFLICT(key_hash) DO UPDATE SET "
                "requests=requests+1, tokens=tokens+?, updated=?",
                (key_hash, 1, tokens, time.time(), tokens, time.time()),
            )

    def usage(self, key_hash: str) -> dict:
        rows = self._q("SELECT requests, tokens FROM usage WHERE key_hash=?", (key_hash,))
        if not rows:
            return {"requests": 0, "tokens": 0}
        return {"requests": rows[0]["requests"], "tokens": rows[0]["tokens"]}


@dataclass
class Principal:
    tenant: str
    key_hash: str
    admin: bool = False


class AuthError(Exception):
    def __init__(self, status: int, message: str):
        self.status = status
        self.message = message
        super().__init__(message)


class Gate:
    def __init__(self, store: KeyStore, *, server_key: str | None = None, open_mode: bool = False):
        self.store = store
        self.server_key = server_key or os.environ.get("SWIND_SERVER_KEY")
        self.open_mode = open_mode

    def admit(self, authorization: str | None, api_key_header: str | None) -> Principal:
        raw = None
        if authorization and authorization.lower().startswith("bearer "):
            raw = authorization[7:].strip()
        elif api_key_header:
            raw = api_key_header.strip()
        if raw and self.server_key and hmac.compare_digest(raw, self.server_key):
            return Principal(tenant="default", key_hash="legacy-env", admin=True)
        if raw:
            row = self.store.lookup(raw)
            if row is None:
                raise AuthError(401, "invalid_api_key")
            usage = self.store.usage(row["key_hash"])
            if row["quota_requests"] is not None and usage["requests"] >= row["quota_requests"]:
                raise AuthError(429, "quota_exhausted")
            return Principal(tenant=row["tenant"], key_hash=row["key_hash"], admin=False)
        if self.open_mode or (self.server_key is None and not self.store.list_keys()):
            return Principal(tenant="default", key_hash="anonymous", admin=True)
        raise AuthError(401, "api_key_required")
