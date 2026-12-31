#!/usr/bin/env python3
"""Serve the feature graph of the repository this runs in, read again from GitHub on every load.

`/` is the page as last read, so it comes at once. The page then asks for `/fresh`, which reads
GitHub, and draws itself again if anything changed. `/feature/NUMBER` is one Feature's description
and Tasks, read from GitHub when the page opens them.
"""

import argparse
import json
import re
import subprocess
import sys
import tempfile
import threading
import urllib.request
import webbrowser
import zlib
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path


class DrawError(Exception):
    pass


def git_directory():
    """The repository's own git directory, which stays when a worktree this was started in is removed."""
    command = ["git", "rev-parse", "--path-format=absolute", "--git-common-dir"]
    run = subprocess.run(command, capture_output=True, text=True)
    if run.returncode != 0:
        raise DrawError(f"serve.py: run this in a clone of the repository to draw ({run.stderr.strip()})")
    return run.stdout.rstrip("\n")


def run_script(name, argument, repository_directory):
    """What a script beside this one prints, as bytes."""
    script = Path(__file__).resolve().with_name(name)
    run = subprocess.run([script, argument], cwd=repository_directory, capture_output=True)
    if run.returncode != 0:
        raise DrawError(run.stderr.decode().strip() or f"{name}: exit {run.returncode}")
    return run.stdout


def draw(repository_directory):
    """The page graph.sh makes now, as bytes."""
    with tempfile.TemporaryDirectory() as directory:
        page = Path(directory, "index.html")
        run_script("graph.sh", page, repository_directory)
        return page.read_bytes()


def repository(page):
    """The repository a page draws, or None if it is not a feature graph."""
    data = re.search(rb'id="data">(.*)</script>', page)
    return json.loads(data[1])["repo"] if data else None


def already_served(url):
    try:
        with urllib.request.urlopen(url, timeout=5) as response:
            return repository(response.read())
    except (OSError, ValueError):
        return None


class Server(ThreadingHTTPServer):
    daemon_threads = True

    def __init__(self, port, directory, page):
        super().__init__(("127.0.0.1", port), Handler)
        self.directory = directory
        self.page = page
        self.drawing = threading.Lock()


class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        # Without this, a site whose name resolves to 127.0.0.1 could read a private repository's graph.
        port = self.server.server_port
        if self.headers["Host"] not in (f"localhost:{port}", f"127.0.0.1:{port}"):
            self.answer(403, "text/plain", b"open this as localhost\n")
        elif self.path == "/":
            self.answer(200, "text/html", self.server.page)
        elif self.path == "/fresh":
            try:
                with self.server.drawing:
                    self.server.page = draw(self.server.directory)
                    page = self.server.page
            except DrawError as error:
                self.answer(502, "text/plain", str(error).encode())
            else:
                self.answer(200, "text/html", page)
        elif feature := re.fullmatch(r"/feature/([1-9][0-9]{0,8})", self.path):
            try:
                details = run_script("details.sh", feature[1], self.server.directory)
            except DrawError as error:
                self.answer(502, "text/plain", str(error).encode())
            else:
                self.answer(200, "application/json", details)
        else:
            self.answer(404, "text/plain", b"only /, /fresh and /feature/NUMBER are here\n")

    def answer(self, status, kind, body):
        self.send_response(status)
        self.send_header("Content-Type", f"{kind}; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *_):
        pass


def main():
    parser = argparse.ArgumentParser(description="Serve the feature graph of the repository this runs in.")
    parser.add_argument("--port", type=int, help="default: one that stays the same for each repository")
    parser.add_argument("--no-open", action="store_true", help="do not open the page in the browser")
    options = parser.parse_args()

    print("Reading GitHub...", flush=True)
    try:
        directory = git_directory()
        page = draw(directory)
    except DrawError as error:
        print(error, file=sys.stderr)
        return 2
    repo = repository(page)
    port = options.port if options.port is not None else 20000 + zlib.crc32(repo.encode()) % 10000
    try:
        server = Server(port, directory, page)
    except OSError as error:
        url = f"http://localhost:{port}"
        if already_served(url) != repo:
            print(f"serve.py: cannot use port {port} ({error}); pick another with --port", file=sys.stderr)
            return 2
        print(f"{repo} is already served at {url}")
        if not options.no_open:
            webbrowser.open(url)
        return 0
    url = f"http://localhost:{server.server_port}"
    print(f"{repo} is at {url} (Ctrl-C stops it)", flush=True)
    if not options.no_open:
        webbrowser.open(url)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        print()
    return 0


if __name__ == "__main__":
    sys.exit(main())
