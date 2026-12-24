"""Réunit la version PC en une seule page, à ouvrir dans un navigateur.

    cargo build --release --target wasm32-unknown-unknown
    python outils/page_pc.py target/wasm32-unknown-unknown/release/rustymaths.wasm rustymaths-pc.html
"""
import base64
import sys
from pathlib import Path

page = Path(__file__).parent.parent / "pc" / "page.html"
application = base64.b64encode(Path(sys.argv[1]).read_bytes()).decode()
html = page.read_text(encoding="utf-8").replace("@APPLICATION@", application)
Path(sys.argv[2]).write_text(html, encoding="utf-8")
