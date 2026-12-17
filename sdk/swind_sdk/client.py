"""HTTP client for the S-wind SaaS gateway."""
from __future__ import annotations

import json
import urllib.error
import urllib.request
from typing import Any


class Client:
    def __init__(self, base_url: str, api_key: str | None = None, *, timeout: float = 120.0):
        self.base_url = base_url.rstrip("/")
        self.api_key = api_key
        self.timeout = timeout

    def _headers(self) -> dict[str, str]:
        h = {"Content-Type": "application/json", "Accept": "application/json"}
        if self.api_key:
            h["Authorization"] = f"Bearer {self.api_key}"
        return h

    def _request(self, method: str, path: str, body: dict | None = None) -> dict[str, Any]:
        data = None if body is None else json.dumps(body).encode("utf-8")
        req = urllib.request.Request(
            self.base_url + path,
            data=data,
            headers=self._headers(),
            method=method,
        )
        try:
            with urllib.request.urlopen(req, timeout=self.timeout) as resp:
                return json.loads(resp.read().decode("utf-8"))
        except urllib.error.HTTPError as exc:
            detail = exc.read().decode("utf-8", errors="replace")
            raise RuntimeError(f"HTTP {exc.code}: {detail}") from exc

    def health(self) -> dict:
        return self._request("GET", "/v1/health")

    def packs(self) -> dict:
        return self._request("GET", "/v1/packs")

    def route(self, request: dict) -> dict:
        return self._request("POST", "/v1/route", {"request": request})

    def assemble(self, request: dict, evidence: dict, *, dir: str | None = None) -> dict:
        body: dict[str, Any] = {"request": request, "evidence": evidence}
        if dir:
            body["dir"] = dir
        return self._request("POST", "/v1/assemble", body)

    def export_from_evidence(
        self, pack: str, evidence: dict, *, dir: str | None = None, channels: str | None = None
    ) -> dict:
        body: dict[str, Any] = {"pack": pack, "evidence": evidence}
        if dir:
            body["dir"] = dir
        if channels:
            body["channels"] = channels
        return self._request("POST", "/v1/export/from-evidence", body)

    def explore(
        self,
        sequence: str,
        *,
        mode: str = "full",
        save_pending: bool = False,
    ) -> dict:
        """Fate explores (Formula/Grade); Voyager reverse-audits when mode=full."""
        return self._request(
            "POST",
            "/v1/explore",
            {"sequence": sequence, "mode": mode, "save_pending": save_pending},
        )

    def pipeline(self, manifest: str) -> dict:
        """Run industry pipeline manifest (or directory of manifests)."""
        return self._request("POST", "/v1/pipeline", {"manifest": manifest})
