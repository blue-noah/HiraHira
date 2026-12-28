#!/usr/bin/env python3
"""Makes a built site keep its game for when there is no network (ADR 0052).

Usage: offline.py <folder of the site> [address of a file ...]

The page is /play. Its files are those it names with a fingerprint (?v=...) and the addresses given,
which must change with their content too, as those in /v/ and in /player-build/ do, with a fingerprint for a folder. The script writes the build's fingerprint in the page, and
/play-worker.js: the service worker with the list of the files, or, if the page does not ask for a
worker any more (site/data/offline.toml), the one that removes itself. Running it again on the same
folder gives the same result.
"""

import base64
import hashlib
import json
import pathlib
import re
import sys

WORKERS = pathlib.Path(__file__).resolve().parent.parent / "web" / "worker"
MARK = re.compile(r'(<meta name="hirahira-build" content=")[0-9a-f]*(">)')


def once(pattern, replacement, text):
    text, count = re.subn(pattern, lambda match: match.expand(replacement), text)
    if count != 1:
        sys.exit(f"offline.py: {count} places for {replacement!r}, not one")
    return text


def main():
    folder, given = pathlib.Path(sys.argv[1]), sys.argv[2:]
    page = folder / "play.html"
    blank = once(MARK, r"\1\2", page.read_text(encoding="utf-8"))
    named = re.findall(r"""["'(](/[\w./-]+\?v=[0-9a-f]{12})["')]""", blank)
    files = []
    for address in sorted({*named, *given}):
        if not re.search(r"^/(v|player-build)/[0-9a-f]{12}/|\?v=[0-9a-f]{12}$", address):
            sys.exit(f"offline.py: the address {address} does not change with its content")
        file = folder / address.split("?")[0].lstrip("/")
        # Cloudflare Pages serves an HTML file without its extension, and a folder's index.html, and adds
        # its beacon to them: their content is not checked, their address is enough.
        page_of = file / "index.html" if address.endswith("/") else file.with_name(file.name + ".html")
        html = not file.is_file()
        content = (page_of if html else file).read_bytes()
        digest = hashlib.sha256(content).digest()
        files.append([address, "" if html else f"sha256-{base64.b64encode(digest).decode()}", len(content), digest.hex()])
    keeps = "serviceWorker?.register(" in blank
    worker = (WORKERS / ("play-worker.js" if keeps else "removal-worker.js")).read_text(encoding="utf-8")
    build = hashlib.sha256("\n".join([blank, worker, json.dumps(files)]).encode()).hexdigest()[:12]
    page.write_text(once(MARK, rf"\g<1>{build}\2", blank), encoding="utf-8")
    if keeps:
        lists = ",\n".join("  " + json.dumps(entry[:2]) for entry in files)
        worker = once(r'(?m)^const BUILD = "";$', f'const BUILD = "{build}";', worker)
        worker = once(r"(?m)^const PAGES = \[\];$", 'const PAGES = ["/play"];', worker)
        worker = once(r"(?m)^const FILES = \[\];$", f"const FILES = [\n{lists},\n];", worker)
    (folder / "play-worker.js").write_text(worker, encoding="utf-8")
    size = page.stat().st_size + sum(entry[2] for entry in files)
    kept = f"{len(files)} files and the page, {size / 1024:.0f} KiB" if keeps else "nothing: the worker removes itself"
    print(f"build {build} keeps {kept}")


if __name__ == "__main__":
    main()
