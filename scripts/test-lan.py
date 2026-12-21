"""Verify the optional HTTPS proxy on loopback only, using disposable data."""
import json
import os
from pathlib import Path
import ssl
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request

origin = "https://localhost:37443"


def check(client, path, status, *, host="localhost:37443", source=origin, body=None):
    req = urllib.request.Request(origin + path,
                                 headers={"Host": host, "Origin": source, "x-fila-client": "web",
                                          "Content-Type": "application/json"},
                                 data=json.dumps(body).encode() if body is not None else None)
    try:
        with client.open(req, timeout=4) as response:
            assert status == response.status
            return json.load(response)
    except urllib.error.HTTPError as error:
        if status != error.code:
            raise


def run(resources, temp):
    key, cert = temp/"private.pem", temp/"cert.pem"
    subprocess.run(["openssl", "req", "-x509", "-nodes", "-newkey", "rsa:2048",
                    "-subj", "/CN=localhost", "-addext", "subjectAltName=DNS:localhost",
                    "-days", "1", "-keyout", key, "-out", cert], check=True,
                   stderr=subprocess.DEVNULL)
    env = dict(PATH=os.environ["PATH"], HOME=str(temp), FILA_LOCAL="1",
               FILA_LAN_IP="127.0.0.1", FILA_LAN_ORIGIN=origin, FILA_LAN_KEY=str(key),
               FILA_LAN_CERT=str(cert), FILA_DATA_DIR=str(temp/"test"), PORT="3275",
               HOSTNAME="127.0.0.1", NEXT_TELEMETRY_DISABLED="1", NODE_ENV="production")
    processes = []
    try:
        for args, cwd in [([resources/"fila-api"], temp),
                          ([resources/"node", "server.js"], resources/"web"),
                          ([resources/"node", "scripts/lan.mjs"], Path.cwd())]:
            processes.append(subprocess.Popen(args, cwd=cwd, env=env))
        client = urllib.request.build_opener(urllib.request.ProxyHandler({}),
                urllib.request.HTTPSHandler(context=ssl.create_default_context(cafile=str(cert))))
        for attempt in range(80):
            if any(p.poll() is not None for p in processes):
                raise RuntimeError("Uno de los servicios no pudo arrancar.")
            try:
                assert check(client, "/api/health", 200)["mode"] == "local"
                break
            except urllib.error.URLError:
                time.sleep(.2)
        else:
            raise TimeoutError("No se obtuvo una respuesta HTTPS.")
        check(client, "/api/health", 403, host="other.invalid")
        check(client, "/api/relay", 403)
        check(client, "/api/auth/start", 403, body={"email":"demo@example.invalid"})
        check(client, "/api/menu/lluna", 403, source="https://other.invalid",body={"locale":"es"})
        check(client, "/api/menu/lluna", 401, body={"locale":"es"})
        print("HTTPS verificado en bucle local. Anfitrión, origen, alta y relé protegidos.")
    finally:
        for process in reversed(processes):
            if process.poll() is None:
                process.terminate()
            process.wait(timeout=10)


if __name__ == "__main__":
    if not __debug__:
        sys.exit("Ejecuta sin optimizar las aserciones.")
    with tempfile.TemporaryDirectory() as path:
        run(Path(sys.argv[1]).resolve(), Path(path))
