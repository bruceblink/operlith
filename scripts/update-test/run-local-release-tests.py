#!/usr/bin/env python3
"""Run synthetic old/new release tests over loopback HTTPS on macOS/Linux."""
import functools
import http.server
import os
from pathlib import Path
import ssl
import subprocess
import tempfile
import threading

REPOSITORY_ROOT = Path(__file__).resolve().parents[2]
LEGACY = "/bruceblink/ramag-platform/releases"
RENAMED = "/bruceblink/operlith/releases"
TAG = "v1.1.0"


def run_fixture(repo):
    release_path = f"/bruceblink/{repo}/releases"
    with tempfile.TemporaryDirectory(prefix="ramag-local-release-") as directory:
        root = Path(directory)
        (root / "html").mkdir()
        (root / "logs").mkdir()
        subprocess.run(
            [
                "openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes",
                "-days", "1", "-keyout", str(root / "key.pem"),
                "-out", str(root / "cert.pem"), "-subj", "/CN=github.com",
                "-addext", "subjectAltName=DNS:github.com",
            ],
            check=True,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )

        class Handler(http.server.SimpleHTTPRequestHandler):
            def log_message(self, fmt, *args):
                with (root / "logs/access.log").open("a", encoding="utf-8") as log:
                    log.write(fmt % args + "\n")

            def do_HEAD(self):
                if self.path == LEGACY + "/latest":
                    target = RENAMED + "/latest" if repo == "operlith" else f"{LEGACY}/tag/{TAG}"
                elif self.path == RENAMED + "/latest" and repo == "operlith":
                    target = f"{RENAMED}/tag/{TAG}"
                elif self.path == f"{release_path}/tag/{TAG}":
                    self.send_response(200)
                    self.end_headers()
                    return
                else:
                    super().do_HEAD()
                    return
                self.send_response(302)
                self.send_header("Location", "https://github.com" + target)
                self.end_headers()

        handler = functools.partial(Handler, directory=str(root / "html"))
        with http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler) as server:
            context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
            context.load_cert_chain(root / "cert.pem", root / "key.pem")
            server.socket = context.wrap_socket(server.socket, server_side=True)
            worker = threading.Thread(target=server.serve_forever, daemon=True)
            worker.start()
            env = os.environ.copy()
            env.update(
                RAMAG_UPDATE_TEST_ROOT=str(root),
                RAMAG_UPDATE_TEST_PORT=str(server.server_port),
                RAMAG_UPDATE_TEST_REPOSITORY=repo,
            )
            print(f"HTTPS fixture: {repo}", flush=True)
            try:
                subprocess.run(
                    [
                        "cargo", "test", "--locked", "-p", "ramag-infra-update",
                        "--lib", "local_release_tests", "--", "--ignored", "--test-threads=1",
                    ],
                    cwd=REPOSITORY_ROOT,
                    env=env,
                    check=True,
                )
            finally:
                server.shutdown()
                worker.join()


if __name__ == "__main__":
    for repository in ("ramag-platform", "operlith"):
        run_fixture(repository)
