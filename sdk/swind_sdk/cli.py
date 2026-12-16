"""Console entry for encrypted / source SDK."""
from __future__ import annotations

import argparse
import json
import sys


def main(argv: list[str] | None = None) -> int:
    argv = list(sys.argv[1:] if argv is None else argv)
    parser = argparse.ArgumentParser(prog="swind-sdk", description="S-wind SaaS / inf-vein SDK")
    sub = parser.add_subparsers(dest="cmd", required=True)

    p_serve = sub.add_parser("serve", help="Run SaaS HTTP gateway")
    p_serve.add_argument("--host", default="127.0.0.1")
    p_serve.add_argument("--port", type=int, default=8788)
    p_serve.add_argument("--db", default=None, help="Tenancy sqlite path")
    p_serve.add_argument("--swind-bin", default=None)
    p_serve.add_argument("--open", action="store_true", help="Open mode (no API keys)")

    p_keys = sub.add_parser("keys", help="Manage SaaS API keys")
    p_keys.add_argument("action", choices=["add", "list", "revoke"])
    p_keys.add_argument("--tenant", default="default")
    p_keys.add_argument("--db", default=None)
    p_keys.add_argument("--label", default="")
    p_keys.add_argument("--prefix", default=None, help="Hash prefix for revoke")

    p_install = sub.add_parser("install-inf-vein", help="Register Fate Operations into inf-vein")
    p_install.add_argument("--swind-bin", default=None)

    args = parser.parse_args(argv)
    if args.cmd == "serve":
        from .saas_server import serve

        serve(host=args.host, port=args.port, db=args.db, swind_bin=args.swind_bin, open_mode=args.open)
        return 0
    if args.cmd == "keys":
        from .tenancy import KeyStore, default_db

        store = KeyStore(args.db or default_db())
        if args.action == "add":
            key = store.add_key(args.tenant, label=args.label)
            print(json.dumps({"tenant": args.tenant, "api_key": key}, indent=2))
            print("Store the api_key now; only the SHA-256 hash is retained.", file=sys.stderr)
        elif args.action == "list":
            print(json.dumps(store.list_keys(), indent=2))
        else:
            n = store.revoke(args.prefix or "")
            print(json.dumps({"revoked": n}))
        return 0
    if args.cmd == "install-inf-vein":
        from .bridge import install

        names = install(swind_bin=args.swind_bin)
        print(json.dumps({"registered": names}, indent=2))
        return 0
    return 2


if __name__ == "__main__":
    raise SystemExit(main())
