"""Recupera una copia completa de Filà en una carpeta nueva de un equipo aislado."""
import argparse
import contextlib
import hashlib
import json
import os
from pathlib import Path
import pwd
import re
import shutil
import sqlite3
import stat
import subprocess
import sys
import tarfile
import tempfile
import uuid

ENV = {"PATH": "/usr/bin:/bin", "LC_ALL": "C", "HOME": "/"}
NULL = subprocess.DEVNULL
UNITS = ("fila.service", "fila-canales.service", "fila-canales.timer")
PROFILE = "var/lib/fila/local"
ERROR = "Copia incompleta, alterada o en un formato incompatible."
CHUNK = 1024 * 1024


class Refused(Exception):
    """Mostrar solo errores para el operador, sin secretos ni contenido recuperado."""


def require(ok, message=ERROR):
    if not ok:
        raise Refused(message)


def private(folder):
    info = folder.lstat()
    require(stat.S_ISDIR(info.st_mode) and info.st_uid == os.getuid()
            and not info.st_mode & 0o077 and folder.resolve() == folder,
            "Usa una carpeta privada propia, sin enlaces y con permisos 0700.")


def regular(file, maximum=None):
    info = file.lstat()
    require(stat.S_ISREG(info.st_mode) and info.st_nlink == 1
            and info.st_size > 0 and not info.st_mode & 0o022
            and (not maximum or info.st_size <= maximum))
    return info


def checksum(file):
    digest = hashlib.sha256()
    with file.open("rb") as source:
        for chunk in iter(lambda: source.read(CHUNK), b""):
            digest.update(chunk)
    return (digest.hexdigest() + "  " + file.name + "\n").encode("ascii")


@contextlib.contextmanager
def plaintext(encrypted, identity):
    # Consume age to EOF even if the tar reader has already seen end markers.
    with encrypted.open("rb") as source, subprocess.Popen(
            ["age", "-d", "-i", str(identity)], stdin=source, stdout=subprocess.PIPE,
            stderr=NULL, env=ENV) as child:
        try:
            yield child.stdout
            while child.stdout.read(CHUNK):
                pass
            require(child.wait() == 0, "age no pudo descifrar la copia completa con esta identidad.")
        finally:
            child.stdout.close()
            if child.poll() is None:
                child.kill()


def manifest(source, identity, pin, legacy):
    regular(source / "SHA256SUMS", 4096)
    sums = (source / "SHA256SUMS").read_bytes()
    fingerprint = hashlib.sha256(sums).hexdigest()
    if pin is not None:
        require(re.fullmatch(r"[a-f0-9]{64}", pin) and fingerprint == pin,
                "La huella de SHA256SUMS difiere de la conservada fuera de la copia.")
    version = source / "version.json"
    files = {entry.name for entry in source.iterdir()}
    remote = version.name not in files
    index = None
    archived_version = None
    if not legacy:
        regular(source / "indice.age", 32768)
        with plaintext(source / "indice.age", identity) as content:
            index = content.read(16385)
            require(0 < len(index) <= 16384)
        if index.startswith(b"{"):
            data = json.loads(index)
            require(isinstance(data, dict) and set(data) == {"version", "checksums"})
            archived_version = data["version"].encode("utf-8")
            index = data["checksums"].encode("ascii")
    if remote:
        require(pin and archived_version, "La copia externa requiere el índice cifrado y --huella.")
        raw = archived_version
    else:
        regular(version, 8192)
        raw = version.read_bytes()
        require(archived_version is None or raw == archived_version)
    require(0 < len(raw) <= 8192)
    meta = json.loads(raw.decode("utf-8"))
    require(isinstance(meta, dict) and meta.get("motor") in ("SQLite", "PostgreSQL"))
    require(re.fullmatch(r"/opt/fila-[0-9]{1,6}\.[0-9]{1,6}\.[0-9]{1,6}", meta.get("anterior", "")))
    require(isinstance(meta.get("temporizador_activo"), bool))
    require(meta.get("unidades") in ([UNITS[0]], list(UNITS)))
    expected_format = 3 if archived_version is not None else 2
    require(("formato" not in meta and legacy) or (meta.get("formato") == expected_format and not legacy),
            "Revisa la versión de la copia. Usa --formato-anterior solo para copias previas a 0.15.33.")
    names = ["perfil.tar.age"]
    if meta["motor"] == "PostgreSQL":
        names.append("postgres.dump.age")
    allowed_files = set(names) | {"SHA256SUMS"}
    if not remote:
        allowed_files.add(version.name)
    if not legacy:
        allowed_files.add("indice.age")
    require(files == allowed_files)
    expected = b""
    for name in names:
        regular(source / name)
        expected += checksum(source / name)
    if not legacy:
        expected += (hashlib.sha256(raw).hexdigest() + "  version.json\n").encode("ascii")
        require(index == expected)
        expected += checksum(source / "indice.age")
    require(sums == expected)
    return meta, fingerprint


def allowed(name, units):
    pieces = name.split("/")
    require(0 < len(name) <= 4096 and len(pieces) <= 100 and not set(pieces) & {"", ".", ".."}
            and all(c.isprintable() and c != "\\" for c in name))
    require(pieces[:2] == ["etc", "fila"] or pieces[:3] == ["var", "lib", "fila"]
            or name in {"etc/systemd/system/" + unit for unit in units})
    return pieces


def unpack(stream, target, units):
    # Never use extractall, follow links, execute units or apply archived owners.
    inventory = {}
    with tarfile.open(fileobj=stream, mode="r|", errorlevel=2) as archive:
        for entry in archive:
            require(len(inventory) < 1_000_000 and entry.name not in inventory)
            require(entry.type in (tarfile.DIRTYPE, tarfile.REGTYPE, tarfile.AREGTYPE)
                    and not entry.sparse and not entry.linkname and entry.size >= 0)
            path = target.joinpath(*allowed(entry.name, units))
            inventory[entry.name] = {"uid": entry.uid, "gid": entry.gid, "mode": oct(entry.mode & 0o777)}
            if entry.isdir():
                require(entry.size == 0)
                path.mkdir(mode=0o700, parents=True, exist_ok=True)
                continue
            require(entry.size < shutil.disk_usage(target).free,
                    "No queda espacio para completar la recuperación.")
            path.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
            with archive.extractfile(entry) as src, path.open("xb") as dst:
                shutil.copyfileobj(src, dst, CHUNK)
                require(dst.tell() == entry.size)
                dst.flush()
                os.fsync(dst.fileno())
    require(regular(target / PROFILE / "fila.key").st_size == 32)
    regular(target / "etc/fila/fila.env")
    for name in units:
        regular(target / "etc/systemd/system" / name)
    return inventory


def uuid_of(instance, expected):
    value = str(uuid.UUID(instance))
    require(not expected or value == expected, "La copia pertenece a otra instalación de Filà.")
    return value


def sqlite_profile(target, expected):
    require(sqlite3.sqlite_version_info >= (3, 31), "Usa SQLite 3.31 o posterior en el equipo de recuperación.")
    path = target / PROFILE / "fila.sqlite"
    regular(path)
    # Open only this private recovery tree. SQLite must see the WAL alongside
    # the main database and may need to replay an interrupted journal.
    with contextlib.closing(sqlite3.connect(path.as_uri() + "?mode=rw", uri=True)) as db:
        db.execute("PRAGMA trusted_schema=OFF")
        db.execute("PRAGMA query_only=ON")
        require(db.execute("PRAGMA integrity_check").fetchmany(2) == [("ok",)]
                and db.execute("PRAGMA foreign_key_check").fetchone() is None,
                "La base SQLite recuperada presenta problemas de integridad.")
        require(db.execute("SELECT mode FROM workspace_mode WHERE singleton=1").fetchone() == ("local",))
        result = db.execute("SELECT instance FROM installation WHERE singleton=1").fetchone()
        require(result)
        return uuid_of(result[0], expected)


def postgres_local(dump, socket, port, expected):
    # An explicit local socket and peer account, no settings from the source
    # system. Restore only trusted archives on a separate recovery cluster.
    require(socket.is_absolute() and socket.resolve() == socket and socket.is_dir()
            and re.fullmatch(r"/[A-Za-z0-9_./-]+", str(socket)) and 1 <= port <= 65535,
            "Selecciona un directorio de socket PostgreSQL local y su puerto.")
    require(stat.S_ISSOCK((socket / (".s.PGSQL." + str(port))).lstat().st_mode),
            "No se encuentra el socket de PostgreSQL.")
    env = {**ENV, "PGHOST": str(socket), "PGPORT": str(port), "PGCONNECT_TIMEOUT": "10",
           "PGUSER": pwd.getpwuid(os.getuid()).pw_name, "PGPASSFILE": "/dev/null"}

    def sql(database, raw):
        r = subprocess.run(["psql", "-X", "-w", "-qAt", "-v", "ON_ERROR_STOP=1",
                            "-d", database, "-c", raw], stdin=NULL,
                           stdout=subprocess.PIPE, stderr=NULL, env=env)
        require(not r.returncode, "Falló una operación del clúster de recuperación.")
        return r.stdout.decode("ascii").strip()

    require(sql("postgres", "SELECT rolcreatedb AND NOT rolsuper FROM pg_catalog.pg_roles "
                "WHERE rolname=current_user") == "t",
            "Usa una cuenta local con CREATEDB sin privilegios de superusuario.")
    db = "fila_recuperada_" + uuid.uuid4().hex
    # Deny PUBLIC access before opening the new database for connections.
    sql("postgres", "CREATE DATABASE " + db + " TEMPLATE template0 ALLOW_CONNECTIONS false")
    print("Base nueva de recuperación local", db, flush=True)
    sql("postgres", "REVOKE ALL ON DATABASE " + db + " FROM PUBLIC")
    sql("postgres", "ALTER DATABASE " + db + " ALLOW_CONNECTIONS true")
    result = subprocess.run(["pg_restore", "--format=custom", "--no-password", "--no-owner",
                             "--no-acl", "--exit-on-error", "--single-transaction",
                             "--dbname", db, str(dump)], stdin=NULL, stdout=NULL, stderr=NULL, env=env)
    require(not result.returncode, "Falló pg_restore. Mantén aislada la base nueva y revisa el volcado.")
    instance = sql(db, "SELECT i.instance FROM public.installation i, public.workspace_mode w "
                       "WHERE i.singleton=1 AND w.singleton=1 AND w.mode='local'")
    return db, uuid_of(instance, expected)


def write_json(path, value):
    with path.open("x", encoding="utf-8") as out:
        json.dump(value, out, ensure_ascii=False, indent=2)
        out.write("\n")
        out.flush()
        os.fsync(out.fileno())


def recover(args):
    source, target, key = args.copia.absolute(), args.destino.absolute(), args.identidad.absolute()
    private(source)
    private(target.parent)
    require(not os.path.lexists(target) and not target.is_relative_to(source),
            "Selecciona una carpeta nueva fuera de la copia original.")
    info = regular(key, 16384)
    require(key.resolve() == key and info.st_uid == os.getuid() and not info.st_mode & 0o077
            and not key.is_relative_to(source), "Usa tu identidad privada fuera de la carpeta de la copia.")
    require(shutil.which("age", path=ENV["PATH"]), "Instala age en el equipo de recuperación.")
    meta, fingerprint = manifest(source, key, args.huella, args.formato_anterior)
    if args.instancia is not None:
        uuid_of(args.instancia, args.instancia)
    pg = meta["motor"] == "PostgreSQL"
    if args.postgres_local:
        require(pg and args.huella and args.instancia,
                "La creación de base local requiere una copia PostgreSQL, --huella y --instancia.")
        require(all(shutil.which(name, path=ENV["PATH"]) for name in ("psql", "pg_restore")),
                "Instala psql y pg_restore en el equipo aislado.")
    summary = {"motor": meta["motor"], "version": meta["anterior"].split("fila-")[-1],
               "huella": fingerprint, "temporizador_activo": meta["temporizador_activo"]}
    # Reserve the outer directory exclusively. Publish only the finished tree.
    target.mkdir(mode=0o700)
    try:
        with tempfile.TemporaryDirectory(prefix=".en-curso-", dir=target) as folder:
            stage = Path(folder)
            with plaintext(source / "perfil.tar.age", key) as stream:
                permissions = unpack(stream, stage, meta["unidades"])
            write_json(stage / "permisos.json", permissions)
            if pg:
                dump = stage / "postgres.dump"
                with plaintext(source / "postgres.dump.age", key) as content, dump.open("xb") as output:
                    shutil.copyfileobj(content, output, CHUNK)
                    output.flush()
                    os.fsync(output.fileno())
                with dump.open("rb") as file:
                    require(file.read(5) == b"PGDMP")
                if args.postgres_local:
                    name, installation = postgres_local(dump, args.postgres_local, args.puerto, args.instancia)
                    summary.update(base=name, instancia=installation)
                else:
                    summary["estado"] = "volcado_pendiente"
            else:
                summary["instancia"] = sqlite_profile(stage, args.instancia)
            write_json(stage / "recuperacion.json", summary)
            stage.rename(target / "recuperada")
    except BaseException:
        with contextlib.suppress(OSError):
            target.rmdir()
        raise
    print("Recuperación preparada en", target / "recuperada")
    if pg and not args.postgres_local:
        print("El volcado PostgreSQL queda pendiente de importar en una base nueva.")
    print("Revisa permisos, sesiones, colas, credenciales y movimientos antes de activar el servicio.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("copia", type=Path, help="Carpeta completa de una copia de confianza")
    parser.add_argument("--destino", required=True, type=Path, help="Ruta nueva en una carpeta privada")
    parser.add_argument("--identidad", required=True, type=Path, help="Identidad privada de age")
    parser.add_argument("--huella", help="SHA-256 de SHA256SUMS guardado por separado")
    parser.add_argument("--instancia", help="UUID de la instalación original")
    parser.add_argument("--formato-anterior", action="store_true", help="Solo para copias anteriores a 0.15.33")
    parser.add_argument("--postgres-local", type=Path, help="Socket de un clúster aislado para crear una base")
    parser.add_argument("--puerto", type=int, default=5432)
    args = parser.parse_args()
    require(sys.platform == "linux" and os.geteuid() != 0 and sys.version_info >= (3, 10)
            and sys.flags.isolated, "Usa /usr/bin/python3 -I -B en Linux con una cuenta sin privilegios.")
    os.umask(0o077)
    recover(args)


if __name__ == "__main__":
    try:
        main()
    except (Exception, KeyboardInterrupt) as error:
        print(str(error) if isinstance(error, Refused) else
              "No se completó la recuperación. Revisa las rutas, el espacio y el formato de la copia.",
              file=sys.stderr)
        sys.exit(1)
