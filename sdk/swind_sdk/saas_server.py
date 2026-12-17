"""Minimal SaaS HTTP surface for S-wind product delivery (stdlib only)."""
from __future__ import annotations

import json
import os
import tempfile
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from typing import Any
from urllib.parse import urlparse

from . import runner
from .tenancy import AuthError, Gate, KeyStore, default_db, estimate_tokens


def _json_body(handler: BaseHTTPRequestHandler) -> dict:
    length = int(handler.headers.get("Content-Length") or 0)
    raw = handler.rfile.read(length) if length else b"{}"
    try:
        data = json.loads(raw.decode("utf-8"))
    except json.JSONDecodeError as exc:
        raise ValueError("invalid_json") from exc
    if not isinstance(data, dict):
        raise ValueError("body_must_be_object")
    return data


class SwindSaaSHandler(BaseHTTPRequestHandler):
    gate: Gate
    swind_bin: str | None
    delivery_root: Path

    def log_message(self, fmt: str, *args) -> None:
        print("[%s] %s" % (self.log_date_time_string(), fmt % args))

    def _send(self, status: int, payload: Any) -> None:
        body = json.dumps(payload, ensure_ascii=False).encode("utf-8")
        self.send_response(status)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def _auth(self):
        return self.gate.admit(self.headers.get("Authorization"), self.headers.get("X-API-Key"))

    def do_GET(self) -> None:
        path = urlparse(self.path).path
        try:
            principal = self._auth()
        except AuthError as exc:
            return self._send(exc.status, {"error": exc.message})
        if path == "/v1/health":
            return self._send(200, {"ok": True, "service": "swind-saas", "tenant": principal.tenant})
        if path == "/v1/packs":
            try:
                text = runner.list_packs(binary=self.swind_bin)
            except runner.SwindError as exc:
                return self._send(500, {"error": str(exc)})
            return self._send(200, {"tenant": principal.tenant, "stdout": text})
        if path == "/v1/usage":
            usage = self.gate.store.usage(principal.key_hash)
            return self._send(200, {"tenant": principal.tenant, **usage})
        self._send(404, {"error": "not_found"})

    def do_POST(self) -> None:
        path = urlparse(self.path).path
        try:
            principal = self._auth()
        except AuthError as exc:
            return self._send(exc.status, {"error": exc.message})
        try:
            body = _json_body(self)
        except ValueError as exc:
            return self._send(400, {"error": str(exc)})
        try:
            if path == "/v1/route":
                result = runner.route(body.get("request") or body, binary=self.swind_bin)
            elif path == "/v1/explore":
                sequence = body.get("sequence")
                if not isinstance(sequence, str) or not sequence.strip():
                    return self._send(400, {"error": "sequence_required"})
                result = runner.explore(
                    sequence.strip(),
                    mode=str(body.get("mode") or "full"),
                    save_pending=bool(body.get("save_pending")),
                    binary=self.swind_bin,
                )
            elif path == "/v1/pipeline":
                manifest = body.get("manifest")
                if not isinstance(manifest, str) or not manifest.strip():
                    return self._send(400, {"error": "manifest_required"})
                result = runner.pipeline(manifest.strip(), binary=self.swind_bin)
            elif path == "/v1/assemble":
                request = body.get("request")
                evidence = body.get("evidence")
                if not isinstance(request, dict) or not isinstance(evidence, dict):
                    return self._send(400, {"error": "request_and_evidence_required"})
                out = body.get("dir")
                delivery = Path(out) if out else (self.delivery_root / principal.tenant / "assemble")
                result = runner.assemble(request, evidence, out_dir=delivery, binary=self.swind_bin)
            elif path == "/v1/export/from-evidence":
                pack = body.get("pack")
                evidence = body.get("evidence")
                if not isinstance(pack, str) or not isinstance(evidence, dict):
                    return self._send(400, {"error": "pack_and_evidence_required"})
                out = body.get("dir")
                delivery = Path(out) if out else (self.delivery_root / principal.tenant / pack)
                result = runner.export_from_evidence(
                    pack, evidence, out_dir=delivery, channels=body.get("channels"), binary=self.swind_bin
                )
            else:
                return self._send(404, {"error": "not_found"})
        except runner.SwindError as exc:
            return self._send(500, {"error": str(exc)})
        self.gate.store.charge(principal.key_hash, estimate_tokens(json.dumps(body)))
        result = {**result, "tenant": principal.tenant}
        self._send(200, result)


def serve(
    *,
    host: str = "127.0.0.1",
    port: int = 8788,
    db: str | None = None,
    swind_bin: str | None = None,
    open_mode: bool = False,
    delivery_root: str | None = None,
) -> None:
    store = KeyStore(db or default_db())
    gate = Gate(store, open_mode=open_mode)
    root = Path(delivery_root or os.environ.get("SWIND_DELIVERY_ROOT") or (tempfile.gettempdir() + "/swind-saas"))
    root.mkdir(parents=True, exist_ok=True)

    class Bound(SwindSaaSHandler):
        pass

    Bound.gate = gate
    Bound.swind_bin = swind_bin
    Bound.delivery_root = root
    httpd = ThreadingHTTPServer((host, port), Bound)
    print(f"swind-saas listening on http://{host}:{port} delivery={root} open={open_mode}")
    httpd.serve_forever()
