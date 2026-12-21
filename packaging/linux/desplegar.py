"""Mantenimiento de una instalación dedicada de Filà con systemd en Linux."""
import argparse
import contextlib
import datetime
import fcntl
import hashlib
import http.client
import json
import os
from pathlib import Path
import pwd
import re
import shutil
import signal
import stat
import subprocess
import sys
import tempfile
import time
from urllib.parse import unquote
import uuid

CURRENT = Path("/opt/fila")
CONFIG = Path("/etc/fila")
DATA = Path("/var/lib/fila")
STORE = Path("/var/backups/fila")
REPORT = Path("/var/lib/fila-respaldo")
MARKER = Path("/etc/fila-mantenimiento")
UNITS = Path("/etc/systemd/system")
SERVER = "fila.service"
WORKER = "fila-canales.service"
TIMER = "fila-canales.timer"
SYSTEM = {"PATH": "/usr/bin:/bin", "LC_ALL": "C", "HOME": "/"}
NULL = subprocess.DEVNULL


class Refused(Exception):
    """Solo mensajes preparados para el operador. Nunca incluir el entorno."""


def require(value, message):
    if not value:
        raise Refused(message)


def trusted(path, directory=False):
    mode = path.lstat()
    kind = stat.S_ISDIR if directory else stat.S_ISREG
    require(kind(mode.st_mode) and mode.st_uid == 0 and not mode.st_mode & 0o022,
            "Se necesita una ruta de root sin escritura de terceros ni enlaces en " + str(path))


def sync_dir(path):
    fd = os.open(path, os.O_RDONLY | os.O_DIRECTORY)
    try:
        os.fsync(fd)
    finally:
        os.close(fd)


def save(path, data):
    with path.open("x", encoding="utf-8") as file:
        file.write(data)
        file.flush()
        os.fsync(file.fileno())
    sync_dir(path.parent)


def swap(destination):
    tmp = CURRENT.with_name(".fila-" + uuid.uuid4().hex)
    tmp.symlink_to(destination)
    try:
        os.replace(tmp, CURRENT)
        sync_dir(CURRENT.parent)
    finally:
        tmp.unlink(missing_ok=True)


def version(root):
    trusted(root, True)
    trusted(root / "VERSION")
    name = (root / "VERSION").read_text().strip()
    require(re.fullmatch(r"[0-9]{1,6}\.[0-9]{1,6}\.[0-9]{1,6}", name)
            and root == CURRENT.with_name("fila-" + name),
            "Usa la carpeta original /opt/fila-X.Y.Z de cada versión.")
    return tuple(int(part) for part in name.split("."))


def provision(root, gid):
    # The installer extracts a new, root-only directory with umask 077.
    # Make the directory traversable by the service only after its children.
    for folder, dirs, files in os.walk(root, topdown=False, onerror=raise_io):
        for path in [*(Path(folder) / file for file in files), Path(folder)]:
            mode = path.lstat()
            directory = stat.S_ISDIR(mode.st_mode)
            trusted(path, directory)
            require(directory or mode.st_nlink == 1, "Hay enlaces en la versión nueva.")
            os.chown(path, 0, gid, follow_symlinks=False)
            path.chmod(0o750 if directory or mode.st_mode & 0o100 else 0o640)
        require(not any((Path(folder) / name).is_symlink() for name in dirs),
                "Hay enlaces de directorio en la versión nueva.")


def raise_io(error):
    raise error


def systemctl(*args, optional=False):
    run = subprocess.run(["systemctl", "--no-pager", *args], env=SYSTEM,
                         stdin=NULL, stdout=subprocess.PIPE, stderr=NULL, text=True)
    require(run.returncode == 0 or (optional and "LoadState=not-found" in run.stdout),
            "systemd no pudo completar la operación. Consulta el registro del servicio.")
    return run.stdout.strip()


def state(name):
    fields = ("LoadState", "ActiveState", "NeedDaemonReload", "FragmentPath",
              "DropInPaths", "MainPID", "Job")
    raw = systemctl("show", name, *("--property=" + key for key in fields), optional=True)
    result = dict(line.split("=", 1) for line in raw.splitlines() if "=" in line)
    require("LoadState" in result and "ActiveState" in result,
            "No se pudo determinar el estado de " + name)
    return result


def units(old, new):
    selected = []
    for name in (SERVER, WORKER, TIMER):
        info = state(name)
        path = UNITS / name
        if name != SERVER and info["LoadState"] == "not-found":
            require(not os.path.lexists(path), "Revisa las unidades de comunicaciones.")
            continue
        require(info["LoadState"] == "loaded" and info.get("FragmentPath") == str(path)
                and not info.get("DropInPaths") and info.get("NeedDaemonReload") == "no",
                "Revisa la unidad de systemd y sus personalizaciones en " + name)
        for file in (path, old / name, new / name):
            trusted(file)
        require(path.lstat().st_nlink == 1, "Usa una unidad sin enlaces en " + name)
        require(path.read_bytes() == (old / name).read_bytes() == (new / name).read_bytes(),
                "La unidad " + name + " ha cambiado. Sigue la actualización manual.")
        selected.append(name)
    require((TIMER in selected) == (WORKER in selected), "Hay unidades de avisos incompletas.")
    return selected


def live_settings(old):
    # Only accept a running instance launched via the documented service.
    info = state(SERVER)
    require(info["ActiveState"] == "active" and int(info["MainPID"]) > 1,
            "Filà debe estar activo para preparar la actualización.")
    process = Path("/proc") / info["MainPID"]
    require((process / "cwd").readlink() == old, "El proceso activo usa otra versión.")
    names = {b"FILA_HOME", b"FILA_PUBLIC_ORIGIN", b"FILA_DATABASE_URL", b"FILA_PRIMER_ACCESO"}
    live = {}
    for pair in (process / "environ").read_bytes().split(b"\0"):
        key, _, value = pair.partition(b"=")
        if key in names:
            live[key] = value
    expected = {b"FILA_HOME": str(DATA).encode()}
    for file in (CONFIG / "fila.env", CONFIG / "cola.env"):
        if file.name == "cola.env" and not os.path.lexists(file):
            continue
        trusted(file)
        require(not file.stat().st_mode & 0o077, "Protege los archivos .env con modo 0600.")
        for row in file.read_bytes().splitlines():
            row = row.strip()
            if not row or row.startswith((b"#", b";")):
                continue
            key, sep, value = row.partition(b"=")
            require(sep and re.fullmatch(rb"[A-Za-z_][A-Za-z_0-9]*", key) and not row.endswith(b"\\"),
                    "Usa una asignación literal por línea en los archivos .env.")
            if key in names:
                require(key not in expected, "No repitas la configuración de base, origen o ruta.")
                expected[key] = value
    require(expected == live and live.get(b"FILA_PUBLIC_ORIGIN", b"").startswith(b"https://")
            and b"FILA_PRIMER_ACCESO" not in live,
            "Configura el dominio definitivo, el perfil estándar y reinicia tras los cambios de entorno.")
    return live.get(b"FILA_DATABASE_URL", b"").decode("utf-8")


def postgres(url):
    # A strict subset shared by SQLx and libpq. Never pass the URL to pg_dump.
    match = re.fullmatch(
        r"postgres(?:ql)?://(?P<user>[\w.-]+)(?::(?P<password>(?:[A-Za-z0-9._~!$&()*+,=:-]|%[0-9a-fA-F]{2})+))?"
        r"@(?P<host>[A-Za-z0-9][A-Za-z0-9.-]*)(?::(?P<port>[0-9]{1,5}))?/"
        r"(?P<db>[\w.-]+)(?:\?sslmode=(?P<ssl>disable|allow|prefer|require|verify-ca|verify-full))?",
        url, re.ASCII)
    require(match and 1 <= int(match["port"] or "5432") <= 65535,
            "Esta URL de base de datos requiere una copia y actualización manuales.")
    secret = unquote(match["password"] or "", errors="strict")
    require(not any(c in secret for c in "\r\n\0"), "Formato de contraseña de PostgreSQL incompatible.")
    return ({"PGUSER": match["user"], "PGHOST": match["host"], "PGPORT": match["port"] or "5432",
             "PGDATABASE": match["db"], "PGSSLMODE": match["ssl"] or "prefer",
             "PGCONNECT_TIMEOUT": "12"}, secret)


@contextlib.contextmanager
def credentials(connection, user):
    env, secret = connection
    # The service can read the temporary file but cannot replace it.
    with tempfile.TemporaryDirectory(prefix="fila-pg-", dir="/run") as folder:
        path = Path(folder) / "pgpass"
        password = secret.replace("\\", "\\\\").replace(":", "\\:")
        path.write_text("*:*:*:*:" + password + "\n")
        path.chmod(0o600)
        os.chown(path, user.pw_uid, user.pw_gid)
        os.chown(folder, 0, user.pw_gid)
        os.chmod(folder, 0o710)
        yield {**SYSTEM, **env, "PGPASSFILE": str(path)}


def recipient():
    public = CONFIG / "respaldo.age.pub"
    require(public.is_file(), "Falta la clave pública en /etc/fila/respaldo.age.pub.")
    trusted(public)
    key = public.read_text().strip()
    require(re.fullmatch(r"age1[0-9a-z]{58}", key)
            and subprocess.run(["age", "-r", key], stdin=NULL, stdout=NULL, stderr=NULL,
                               env=SYSTEM).returncode == 0,
            "Se necesita una clave pública X25519 válida de age.")
    return key


def encrypted(path, key, command, env=SYSTEM, **options):
    # No shell, no plaintext staging and no success on partial producer output.
    with path.open("xb") as target, subprocess.Popen(
            command, stdin=NULL, stdout=subprocess.PIPE, stderr=NULL, env=env, **options) as producer:
        try:
            with subprocess.Popen(["age", "-r", key], stdin=producer.stdout, stdout=target,
                                  env=SYSTEM, stderr=NULL) as cipher:
                producer.stdout.close()
                require(cipher.wait() == 0 and producer.wait() == 0,
                        "No se pudo completar o cifrar " + path.name)
        finally:
            if producer.poll() is None:
                producer.kill()
        target.flush()
        os.fsync(target.fileno())
    require(path.stat().st_size > 0, "Falta el contenido de la copia.")
    return checksum(path)


def checksum(path):
    digest = hashlib.sha256()
    with path.open("rb") as file:
        for chunk in iter(lambda: file.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest() + "  " + path.name + "\n"


def encrypted_index(path, key, checksums):
    # Link the two payloads and version metadata to a single encrypted index.
    with path.open("xb") as target:
        result = subprocess.run(["age", "-r", key], input=checksums.encode("ascii"),
                                stdout=target, stderr=NULL, env=SYSTEM, timeout=60)
        require(not result.returncode, "No se pudo cifrar el índice de la copia.")
        target.flush()
        os.fsync(target.fileno())
    return checksum(path)


def progress(gid, name, data):
    # The service only has read access to these summaries, never to STORE.
    # A reporting error must not prevent a backup or block the restart.
    try:
        trusted(REPORT.parent, True)
        REPORT.mkdir(mode=0o700, exist_ok=True)
        trusted(REPORT, True)
        os.chown(REPORT, 0, gid, follow_symlinks=False)
        REPORT.chmod(0o750)
        with tempfile.TemporaryDirectory(dir=REPORT) as folder:
            temp = Path(folder) / "estado"
            save(temp, json.dumps(data) + "\n")
            os.chown(temp, 0, gid)
            temp.chmod(0o640)
            os.replace(temp, REPORT / name)
            sync_dir(REPORT)
    except (OSError, Refused):
        print("No se pudo publicar el estado local de la copia.", file=sys.stderr)


def profile(pg):
    for base in (CONFIG, DATA):
        for folder, dirs, files in os.walk(base, onerror=raise_io):
            for name in dirs + files:
                child = Path(folder) / name
                require(len(str(child)) <= 4096 and len(child.parts) <= 100
                        and name.isprintable() and "\\" not in name,
                        "Hay una ruta incompatible con la recuperación automática.")
                item = child.lstat()
                mode = item.st_mode
                require((stat.S_ISREG(mode) and item.st_nlink == 1) or stat.S_ISDIR(mode),
                        "Hay enlaces o archivos especiales en el perfil. Sigue la copia manual.")
    for name in (["fila.key"] if pg else ["fila.key", "fila.sqlite"]):
        item = DATA / "local" / name
        require(item.is_file() and item.stat().st_size > 0, "Revisa los datos de " + name)
    require((DATA / "local/fila.key").stat().st_size == 32, "Revisa la clave local de Filà.")


def snapshot(folder, key, selected, pg, user, metadata):
    profile(pg)
    sources = [CONFIG, DATA, *(UNITS / name for name in selected)]
    with tempfile.TemporaryDirectory(dir=folder, prefix=".incompleta-") as tmp:
        stage = Path(tmp)
        command = ["tar", "--numeric-owner", "-C", "/", "-cf", "-", "--",
                   *(str(item.relative_to("/")) for item in sources)]
        sums = encrypted(stage / "perfil.tar.age", key, command)
        if pg:
            with credentials(pg, user) as env:
                sums += encrypted(stage / "postgres.dump.age", key,
                                  ["pg_dump", "--format=custom", "--no-password"], env,
                                  user=user.pw_uid, group=user.pw_gid, extra_groups=[])
        save(stage / "version.json", metadata)
        sums += checksum(stage / "version.json")
        # Format 3 can be recovered without exposing version.json to the object store.
        index = json.dumps({"checksums": sums, "version": metadata}, separators=(",", ":"))
        sums += encrypted_index(stage / "indice.age", key, index)
        save(stage / "SHA256SUMS", sums)
        size = sum(item.stat().st_size for item in stage.iterdir())
        stage.rename(folder / "completa")
        sync_dir(folder)
    fingerprint = hashlib.sha256(sums.encode("ascii")).hexdigest()
    print("Copia cifrada guardada en", folder / "completa", flush=True)
    print("Huella del índice SHA-256", fingerprint, flush=True)
    return size, fingerprint


def healthy(port):
    # No proxy settings, cookies, user-supplied host or redirects.
    conn = http.client.HTTPConnection("127.0.0.1", port, timeout=1.5)
    try:
        conn.request("GET", "/api/health")
        response = conn.getresponse()
        return response.status == 200 and json.loads(response.read(1024)) == {
            "status": "ok", "mode": "local"}
    except (OSError, ValueError, http.client.HTTPException):
        return False
    finally:
        conn.close()


def start(expected):
    systemctl("start", SERVER)
    limit = time.monotonic() + 120
    while time.monotonic() < limit:
        info = state(SERVER)
        if info["ActiveState"] == "failed":
            break
        if info["ActiveState"] == "active" and healthy(4275) and healthy(3275):
            pid = int(info["MainPID"])
            if pid > 1 and (Path("/proc") / str(pid) / "cwd").readlink() == expected:
                return
        time.sleep(1)
    raise Refused("Filà no ha podido iniciar la web y la API en dos minutos.")


def reopen(timer):
    if timer:
        systemctl("start", TIMER)
    MARKER.unlink()
    sync_dir(MARKER.parent)


def change(old, new, selected, timer, metadata, backup):
    # Until start(new), only an immutable link and service state can have changed.
    # After start(new), the schema may already be different. Never guess a rollback.
    stopped = attempted = False
    save(MARKER, metadata)
    try:
        if timer:
            systemctl("stop", TIMER)
        if WORKER in selected:
            worker = state(WORKER)
            require(worker["ActiveState"] == "inactive" and worker.get("Job", "") in ("", "0"),
                    "Hay avisos en curso o un fallo de envío. Revisa la cola antes de continuar.")
        stopped = True
        systemctl("stop", SERVER)
        require(state(SERVER)["ActiveState"] == "inactive", "El servidor sigue activo.")
        backup()
        if new != old:
            swap(new)
        attempted = True
        start(new)
        reopen(timer)
    except BaseException:
        if not attempted:
            if CURRENT.readlink() != old:
                swap(old)
            if stopped:
                start(old)
            reopen(timer)
            print("Conservada la instalación anterior.", file=sys.stderr)
        elif MARKER.exists():
            if timer:
                systemctl("stop", TIMER)
            systemctl("stop", SERVER)
        raise


def deploy(action):
    user = pwd.getpwnam("fila")
    require(user.pw_uid and user.pw_gid, "Usa la cuenta de servicio dedicada fila.")
    for path in (CURRENT.parent, CONFIG, UNITS, STORE.parent):
        trusted(path, True)
    require(not os.path.lexists(MARKER),
            "Hay un mantenimiento anterior pendiente. Revisa /etc/fila-mantenimiento.")
    require(CURRENT.is_symlink() and CURRENT.lstat().st_uid == 0, "Revisa el enlace /opt/fila.")
    old = CURRENT.readlink()
    new = Path(__file__).resolve().parent
    previous, target = version(old), version(new)
    if action == "activar":
        require(target > previous, "La versión que se va a activar debe ser posterior.")
    else:
        require(old == new, "Ejecuta la copia desde /opt/fila/desplegar.py.")
    require(stat.S_ISDIR(DATA.lstat().st_mode) and DATA.stat().st_uid == user.pw_uid,
            "Revisa el directorio /var/lib/fila.")
    selected = units(old, new)
    db = live_settings(old)
    pg = postgres(db) if db else None
    for tool in (["tar", "age", "pg_dump"] if pg else ["tar", "age"]):
        require(shutil.which(tool, path=SYSTEM["PATH"]), "Falta instalar " + tool)
    key = recipient()
    if old != new:
        provision(new, user.pw_gid)
    STORE.mkdir(exist_ok=True, mode=0o700)
    trusted(STORE, True)
    require(not STORE.stat().st_mode & 0o077, "Protege /var/backups/fila con permisos 0700.")
    timer = state(TIMER)["ActiveState"] if TIMER in selected else "inactive"
    require(timer in ("inactive", "active"), "Revisa el temporizador de avisos.")
    stamp = datetime.datetime.now(datetime.timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    folder = STORE / (stamp + "-" + uuid.uuid4().hex[:12])
    folder.mkdir(mode=0o700)
    sync_dir(STORE)
    metadata = json.dumps({
        "formato": 3,
        "anterior": str(old), "destino": str(new), "copia": str(folder / "completa"),
        "motor": "PostgreSQL" if pg else "SQLite", "temporizador_activo": timer == "active",
        "unidades": selected,
    }, indent=2) + "\n"
    print("Ventana de mantenimiento. Copia en", folder, flush=True)
    attempt = {"at": int(time.time()), "state": "running"}
    progress(user.pw_gid, "intento.json", attempt)

    def backup():
        size, fingerprint = snapshot(folder, key, selected, pg, user, metadata)
        progress(user.pw_gid, "ultima.json", {
            "at": int(time.time()), "engine": "PostgreSQL" if pg else "SQLite",
            "version": old.name.removeprefix("fila-"), "bytes": size, "fingerprint": fingerprint,
        })
        attempt["state"] = "complete"
        progress(user.pw_gid, "intento.json", attempt)
    try:
        change(old, new, selected, timer == "active", metadata, backup)
    except BaseException:
        if attempt["state"] != "complete":
            progress(user.pw_gid, "intento.json", {**attempt, "state": "failed"})
        raise
    print("Servicio disponible en", new)


def interrupted(*_):
    raise Refused("El operador interrumpió el mantenimiento.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("accion", choices=["activar", "copia"])
    args = parser.parse_args()
    require(sys.platform == "linux" and os.geteuid() == 0 and sys.version_info >= (3, 10)
            and sys.flags.isolated, "Usa sudo /usr/bin/python3 -I -B en Linux con Python 3.10 o posterior.")
    os.umask(0o077)
    os.chdir("/")
    for sig in (signal.SIGTERM, signal.SIGHUP, signal.SIGINT):
        signal.signal(sig, interrupted)
    lock = os.open("/run/fila-despliegue.lock", os.O_CREAT | os.O_RDWR | os.O_NOFOLLOW, 0o600)
    try:
        try:
            fcntl.flock(lock, fcntl.LOCK_NB | fcntl.LOCK_EX)
        except BlockingIOError:
            raise Refused("Ya hay un mantenimiento de Filà en curso.") from None
        deploy(args.accion)
    finally:
        os.close(lock)


if __name__ == "__main__":
    try:
        main()
    except Exception as error:
        print(str(error) if isinstance(error, Refused) else
              "No se pudo completar la operación. Revisa requisitos, rutas y espacio disponible.",
              file=sys.stderr)
        if MARKER.exists():
            print("Mantenimiento activo. Consulta /etc/fila-mantenimiento y la guía de recuperación.",
                  file=sys.stderr)
        sys.exit(1)
