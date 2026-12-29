"""Regression test. Run with Python 3 on Windows from an extracted package."""
from pathlib import Path
import os
import socket
import subprocess
import tempfile

exe = Path(__file__).resolve().parents[1] / "Nava.exe"
with tempfile.TemporaryDirectory() as tmp, socket.socket() as sock:
    sock.bind(("127.0.0.1", 0))
    sock.listen(5)
    endpoint = f"http://127.0.0.1:{sock.getsockname()[1]}"
    env = dict(os.environ, https_proxy=endpoint, no_proxy="localhost", NAVA_SERVICE_UPDATES="0")
    # The listener deliberately never responds. A synchronous join on a
    # metadata request would prevent normal exit after finalizing the MKV.
    result = subprocess.run(
        [exe, "--check", tmp], env=env, timeout=20, check=True,
        stdout=subprocess.PIPE, stderr=subprocess.PIPE,
    )
    if not Path(tmp, "test.log").read_bytes().strip().endswith(b"done"):
        raise RuntimeError("Engine did not finish")
    sock.settimeout(0.2)
    try:
        client, _ = sock.accept()
    except socket.timeout:
        print("Clean shutdown, no metadata connection")
    else:
        client.close()
        raise RuntimeError("Unexpected proxy connection")
