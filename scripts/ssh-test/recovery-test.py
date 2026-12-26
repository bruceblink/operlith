#!/usr/bin/env python3
"""Run the SFTP recovery test with an isolated local OpenSSH service."""

import asyncio
import json
import os
from pathlib import Path
import re
import shlex
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import time
import uuid


SOURCE = Path(__file__).resolve().parent
REMOTE_ROOT = "/home/operlith/operlith-fixture"
DEFAULT_TEST = [
    "cargo", "test", "--locked", "-p", "operlith-tool-ssh", "--lib",
    "real_sftp_error_details_and_confirmed_retry", "--", "--ignored", "--test-threads=1",
]


def checked(arguments, **kwargs):
    return subprocess.run(arguments, check=True, **kwargs)


def compose(root, project):
    return ["docker", "compose", "-p", project, "-f", str(root / "compose.yaml")]


def prepare(root, project):
    build = root / "build"
    build.mkdir()
    for name in ("Dockerfile", "sshd_config", "entrypoint.sh"):
        shutil.copyfile(SOURCE / name, build / name)
    checked(["ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-f", str(root / "id_ed25519")])
    (root / "id_ed25519").chmod(0o600)
    shutil.copyfile(root / "id_ed25519.pub", root / "authorized_keys")
    (root / "authorized_keys").chmod(0o600)
    # The repository Compose file has fixed names and ports. Use a separate project.
    configuration = {"services": {"openssh": {
        "build": {"context": "./build"}, "image": project + ":local",
        "restart": "unless-stopped", "ports": ["127.0.0.1::22"],
        "volumes": ["./authorized_keys:/run/operlith-authorized_keys:ro"],
        "healthcheck": {"test": ["CMD-SHELL", "test -s /run/sshd.pid && kill -0 $$(cat /run/sshd.pid)"],
                        "interval": "2s", "timeout": "5s", "retries": 20, "start_period": "3s"},
    }}}
    (root / "compose.yaml").write_text(json.dumps(configuration))


def connect(root, project):
    command = compose(root, project)
    checked(command + ["up", "--build", "--detach", "--wait", "--wait-timeout", "90"])
    address = subprocess.check_output(command + ["port", "openssh", "22"], text=True).strip()
    if not address.startswith("127.0.0.1:"):
        raise RuntimeError("OpenSSH must bind to loopback")
    port = int(address.rsplit(":", 1)[1])
    host_key = subprocess.check_output(
        command + ["exec", "-T", "openssh", "cat", "/etc/ssh/ssh_host_ed25519_key.pub"], text=True
    ).split()
    (root / "known_hosts").write_text(project + " " + " ".join(host_key[:2]) + "\n")
    (root / "known_hosts").chmod(0o600)
    ssh = ["/usr/bin/ssh", "-F", "/dev/null", "-o", "GlobalKnownHostsFile=/dev/null",
           "-o", "UserKnownHostsFile=" + str(root / "known_hosts"),
           "-o", "HostKeyAlias=" + project, "-o", "StrictHostKeyChecking=yes",
           "-o", "IdentitiesOnly=yes", "-o", "BatchMode=yes", "-o", "ConnectTimeout=5",
           "-i", str(root / "id_ed25519")]
    wrapper = root / "ssh"
    wrapper.write_text("#!/bin/sh\nexec " + shlex.join(ssh) + ' "$@"\n')
    wrapper.chmod(0o700)
    direct = [str(wrapper), "-p", str(port), "operlith@127.0.0.1"]
    if subprocess.check_output(direct + ["id -un"], text=True).strip() != "operlith":
        raise RuntimeError("OpenSSH authentication failed")
    (root / "endpoint.json").write_text(json.dumps({"direct_port": port, "remote_root": REMOTE_ROOT}))


def endpoint(root):
    return json.loads((root / "endpoint.json").read_text())


async def serve(root):
    config = endpoint(root)
    state = {"online": True, "accepted": 0, "forwarded": 0, "cuts": 0}
    active = set()
    stopping = asyncio.Event()

    async def connection(reader, writer):
        state["accepted"] += 1
        upstream = None
        tasks = []
        try:
            if not state["online"]:
                return
            remote, upstream = await asyncio.open_connection("127.0.0.1", config["direct_port"])
            if not state["online"]:
                return
            active.add((writer, upstream))
            state["forwarded"] += 1

            async def copy(source, target):
                while data := await source.read(65536):
                    target.write(data)
                    await target.drain()

            tasks = [asyncio.create_task(copy(reader, upstream)), asyncio.create_task(copy(remote, writer))]
            await asyncio.wait(tasks, return_when=asyncio.FIRST_COMPLETED)
        except (ConnectionError, OSError, asyncio.CancelledError):
            pass
        finally:
            for task in tasks:
                task.cancel()
            if tasks:
                await asyncio.gather(*tasks, return_exceptions=True)
            if upstream is not None:
                active.discard((writer, upstream))
                upstream.close()
            writer.close()

    async def control(reader, writer):
        action = (await reader.readline()).decode().strip()
        if action in ("offline", "stop"):
            state["online"] = False
            if action == "offline":
                state["cuts"] += 1
            for client, remote in tuple(active):
                client.close()
                remote.close()
            if action == "stop":
                stopping.set()
        elif action == "online":
            state["online"] = True
        elif action != "status":
            writer.write(b'{"error":"unknown command"}\n')
            await writer.drain()
            writer.close()
            return
        writer.write((json.dumps({**state, "active": len(active)}) + "\n").encode())
        await writer.drain()
        writer.close()

    server = await asyncio.start_server(connection, "127.0.0.1", 0)
    control_server = await asyncio.start_unix_server(control, path=str(root / "control.sock"))
    (root / "control.sock").chmod(0o600)
    config["relay_port"] = server.sockets[0].getsockname()[1]
    pending = root / "endpoint.pending"
    pending.write_text(json.dumps(config))
    pending.replace(root / "endpoint.json")
    async with server, control_server:
        await stopping.wait()
    (root / "control.sock").unlink(missing_ok=True)


def control(root, action):
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as client:
        client.settimeout(5)
        client.connect(str(root / "control.sock"))
        client.sendall((action + "\n").encode())
        return json.loads(client.makefile("rb").readline())


def watch(root, case):
    prefix = REMOTE_ROOT + "/"
    if not case.startswith(prefix) or not re.fullmatch(r"ui-recovery-[A-Za-z0-9-]+", case[len(prefix):]):
        raise ValueError("expected a dedicated ui-recovery directory")
    # Observe only the size of this case's temporary upload over a direct connection.
    remote = f'''printf 'READY\\n'
end=$(( $(date +%s) + 90 ))
while [ "$(date +%s)" -lt "$end" ]; do
    for file in '{case}'/.target.bin.operlith-upload-*; do
        [ -f "$file" ] || continue
        size=$(stat -c %s "$file")
        if [ "$size" -ge 65536 ]; then printf 'FOUND %s\\n' "$size"; exit 0; fi
    done
    sleep 0.01
done
exit 1
'''
    port = endpoint(root)["direct_port"]
    process = subprocess.Popen([str(root / "ssh"), "-p", str(port), "operlith@127.0.0.1", remote],
                               stdout=subprocess.PIPE, text=True)
    try:
        if process.stdout.readline().strip() != "READY":
            raise RuntimeError("watcher could not connect")
        print("watching", flush=True)
        result = process.stdout.readline().strip()
        if not result.startswith("FOUND ") or process.wait(timeout=5) != 0:
            raise RuntimeError("upload was not observed before deadline")
        print(json.dumps({"observed_bytes": int(result.split()[1]), "relay": control(root, "offline")}), flush=True)
    finally:
        if process.poll() is None:
            process.terminate()
            process.wait(timeout=5)


def stop_child(process):
    try:
        # The test may have exited while a watcher still owns an SSH subprocess.
        os.killpg(process.pid, signal.SIGINT)
        if process.poll() is None:
            process.wait(timeout=10)
    except subprocess.TimeoutExpired:
        try:
            os.killpg(process.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        process.wait()
    except ProcessLookupError:
        process.wait()


def run(arguments):
    project = "operlith-sftp-recovery-" + uuid.uuid4().hex
    image = project + ":local"
    if subprocess.run(["docker", "image", "inspect", image], stdout=subprocess.DEVNULL,
                      stderr=subprocess.DEVNULL).returncode == 0:
        raise RuntimeError("generated test image already exists")
    with tempfile.TemporaryDirectory(prefix="operlith-sftp-", dir="/tmp") as temporary:
        root = Path(temporary).resolve()
        prepare(root, project)
        relay = None
        child = None
        started = False
        try:
            started = True
            connect(root, project)
            relay = subprocess.Popen([sys.executable, str(Path(__file__).resolve()), "serve", str(root)],
                                     start_new_session=True)
            deadline = time.monotonic() + 10
            while "relay_port" not in endpoint(root):
                if relay.poll() is not None or time.monotonic() >= deadline:
                    raise RuntimeError("relay failed to start")
                time.sleep(0.05)
            config = endpoint(root)
            checked([str(root / "ssh"), "-p", str(config["relay_port"]), "operlith@127.0.0.1", "id -un"])
            env = os.environ.copy()
            for key in ("OPERLITH_TEST_SSH_PASSWORD", "OPERLITH_TEST_SSH_ASKPASS_EXECUTABLE"):
                env.pop(key, None)
            env.update({
                "OPERLITH_SSH_RECOVERY_DIR": str(root), "OPERLITH_TEST_SSH_HOST": "127.0.0.1",
                "OPERLITH_TEST_SSH_PORT": str(config["direct_port"]), "OPERLITH_TEST_SSH_USER": "operlith",
                "OPERLITH_TEST_SSH_ROOT": REMOTE_ROOT, "OPERLITH_TEST_SSH_KEY_PATH": str(root / "id_ed25519"),
                "OPERLITH_TEST_SSH_PATH": str(root / "ssh"), "OPERLITH_TEST_SSH_RELAY_PORT": str(config["relay_port"]),
                "OPERLITH_TEST_SSH_RELAY_PATH": str(root / "ssh"),
                "OPERLITH_TEST_SSH_RELAY_CONTROL": str(Path(__file__).resolve()),
            })
            child = subprocess.Popen(arguments or DEFAULT_TEST, env=env, start_new_session=True)
            return child.wait()
        finally:
            if child is not None:
                stop_child(child)
            if relay is not None and relay.poll() is None:
                try:
                    control(root, "stop")
                    relay.wait(timeout=5)
                except (OSError, subprocess.TimeoutExpired):
                    os.killpg(relay.pid, signal.SIGKILL)
                    relay.wait()
            if started:
                try:
                    checked(compose(root, project) + ["down", "--remove-orphans", "--volumes"])
                finally:
                    subprocess.run(["docker", "image", "rm", image], stdout=subprocess.DEVNULL,
                                   stderr=subprocess.DEVNULL, check=False)


def main():
    args = sys.argv[1:]
    if args[:1] == ["serve"]:
        asyncio.run(serve(Path(args[1])))
    elif args[:1] in (["watch-offline"], ["online"], ["offline"], ["status"], ["stop"]):
        root = Path(os.environ["OPERLITH_SSH_RECOVERY_DIR"])
        if args[0] == "watch-offline":
            watch(root, args[1])
        else:
            print(json.dumps(control(root, args[0])))
    elif not args or args == ["run"]:
        return run([])
    elif args[:2] == ["run", "--"] and len(args) > 2 and args[2] == "cargo":
        return run(args[2:])
    else:
        raise SystemExit("usage: recovery-test.py [run [-- cargo ...]]")
    return 0


if __name__ == "__main__":
    def interrupted(_signal, _frame):
        raise KeyboardInterrupt

    signal.signal(signal.SIGTERM, interrupted)
    sys.exit(main())
