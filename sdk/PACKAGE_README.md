# swind-sdk (encrypted)

Private S-wind product SDK: SaaS HTTP gateway, client, and inf-vein Fate Operation bridge.

- **Not** on PyPI. Wheel is AES-256-GCM bytecode (`SWIND_SDK_KEY_FILE`).
- Core algebraic compute stays in the `swind` binary / Rust crate; this SDK routes, assembles, and delivers.
- PENDING scopes are never cleared by drawings, Excel, 3D, or AI answers.

```bash
export SWIND_SDK_KEY_FILE=/path/to/32byte.b64
export SWIND_BIN=/path/to/swind
python -m swind_sdk serve --host 127.0.0.1 --port 8788
```
