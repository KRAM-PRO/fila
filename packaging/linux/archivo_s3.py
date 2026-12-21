"""Archiva copias completas de Filà. No se envía nada sin --enviar."""
import argparse
import base64
import configparser
import contextlib
import datetime
import fcntl
import hashlib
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

STORE = Path("/var/backups/fila")
CONFIG = Path("/etc/fila-s3")
REPORT = Path("/var/lib/fila-respaldo")
MAINTENANCE = Path("/etc/fila-mantenimiento")
LOCK = Path("/run/fila-archivo-s3.lock")
STAMP = r"[0-9]{8}T[0-9]{6}Z"
LOT = STAMP + r"-[0-9a-f]{12}"
HASH = r"[0-9a-f]{64}"
PART = 32 * 1024 * 1024
SEAL = "completa.json"
CONTROL_LIMIT = 4096
AGE = b"age-encryption.org/v1\n"
NULL = subprocess.DEVNULL


class Refused(Exception):
    """Report only messages prepared for the operator."""


def require(ok, message="Archivo incompleto, alterado o en formato incompatible."):
    if not ok:
        raise Refused(message)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def encode(data):
    return json.dumps(data, sort_keys=True, separators=(",", ":"), ensure_ascii=True).encode("ascii")


def protected(path, *, folder=False, limit=None, report=False):
    meta = path.lstat()
    require(path.is_absolute() and path.resolve() == path and meta.st_uid == os.getuid()
            and not meta.st_mode & (0o027 if report else 0o077),
            "Usa rutas propias sin enlaces y con permisos privados.")
    if folder:
        require(stat.S_ISDIR(meta.st_mode))
    else:
        require(stat.S_ISREG(meta.st_mode) and meta.st_nlink == 1 and meta.st_size > 0
                and (not limit or meta.st_size <= limit))
    return meta.st_size


def write(path, data):
    with path.open("xb") as file:
        file.write(data)
        file.flush()
        os.fsync(file.fileno())


def sync(folder):
    fd = os.open(folder, os.O_RDONLY | os.O_DIRECTORY)
    try:
        os.fsync(fd)
    finally:
        os.close(fd)


def atomic(path, data, gid=None):
    with tempfile.TemporaryDirectory(dir=path.parent) as tmp:
        stage = Path(tmp) / "nuevo"
        write(stage, encode(data) + b"\n")
        if gid is not None:
            os.chown(stage, 0, gid)
            stage.chmod(0o640)
        os.replace(stage, path)
        sync(path.parent)


def settings(directory):
    protected(directory, folder=True)
    file = directory / "destino.json"
    protected(file, limit=2048)
    cfg = json.loads(file.read_bytes())
    msg = "Revisa el depósito, la región, el prefijo, el destino HTTPS y la fecha UTC."
    require(isinstance(cfg, dict) and set(cfg) == {"bucket", "region", "prefix", "endpoint", "desde_utc"}
            and all(isinstance(v, str) for v in cfg.values()), msg)
    require(re.fullmatch(r"[a-z0-9][a-z0-9-]{1,61}[a-z0-9]", cfg["bucket"])
            and re.fullmatch(r"[a-z0-9][a-z0-9-]{0,62}", cfg["region"])
            and re.fullmatch(r"[a-z0-9][a-z0-9_-]{0,63}", cfg["prefix"])
            and re.fullmatch(STAMP, cfg["desde_utc"]), msg)
    datetime.datetime.strptime(cfg["desde_utc"], "%Y%m%dT%H%M%SZ")
    endpoint = re.fullmatch(r"https://([a-z0-9.-]{1,253})(?::([0-9]{1,5}))?", cfg["endpoint"])
    require(endpoint and 1 <= int(endpoint[2] or 443) <= 65535
            and all(re.fullmatch(r"[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?", part)
                    for part in endpoint[1].split(".")), msg)
    return cfg


def credentials(directory):
    # Rebuild an isolated profile. No credential_process, external providers,
    # environment shortcuts, redirects, shell evaluation or configuration hooks.
    file = directory / "credenciales"
    protected(file, limit=16384)
    ini = configparser.ConfigParser(interpolation=None)
    ini.read_string(file.read_text(encoding="ascii"))
    required = {"aws_access_key_id", "aws_secret_access_key"}
    require(ini.sections() == ["default"] and not ini.defaults()
            and required <= set(ini["default"]) <= required | {"aws_session_token"}
            and all(re.fullmatch(r"[!-~]{1,12288}", v) for v in ini["default"].values()),
            "Usa un perfil [default] exclusivo con las credenciales de este depósito.")
    return ("[default]\n" + "".join(k + " = " + v + "\n" for k, v in ini["default"].items())).encode("ascii")


def parse_sums(sums, pin):
    require(isinstance(sums, bytes) and 0 < len(sums) <= CONTROL_LIMIT
            and re.fullmatch(HASH, pin) and digest(sums) == pin, "La huella del índice no coincide.")
    lines = sums.decode("ascii").splitlines(keepends=True)
    files = ["perfil.tar.age"]
    if len(lines) == 4:
        files.append("postgres.dump.age")
    files.extend(["version.json", "indice.age"])
    require(len(files) == len(lines))
    hashes = {}
    for key, line in zip(files, lines):
        require(re.fullmatch(HASH + "  " + re.escape(key) + "\n", line))
        hashes[key] = line[:64]
    return hashes


def fingerprint(folder):
    path = folder / "completa"
    protected(folder, folder=True)
    protected(path, folder=True)
    protected(path / "SHA256SUMS", limit=CONTROL_LIMIT)
    return digest((path / "SHA256SUMS").read_bytes())


def package(folder, pin):
    root = folder / "completa"
    sums = (root / "SHA256SUMS").read_bytes()
    hashes = parse_sums(sums, pin)
    require({p.name for p in root.iterdir()} == set(hashes) | {"SHA256SUMS"})
    protected(root / "version.json", limit=8192)
    raw = (root / "version.json").read_bytes()
    require(digest(raw) == hashes.pop("version.json"))
    meta = json.loads(raw)
    require(meta.get("formato") == 3, "Solo se archivan copias completas creadas desde Filà 0.15.34.")
    require(meta.get("motor") == ("PostgreSQL" if "postgres.dump.age" in hashes else "SQLite"))
    sizes = {}
    for name, expected in hashes.items():
        path = root / name
        sizes[name] = protected(path, limit=32768 if name == "indice.age" else None)
        with path.open("rb") as file:
            require(file.read(len(AGE)) == AGE)
            file.seek(0)
            checksum = hashlib.sha256()
            for chunk in iter(lambda: file.read(1024 * 1024), b""):
                checksum.update(chunk)
            require(checksum.hexdigest() == expected)
    # The plaintext version file and the contents of the profile stay local.
    return {"format": 1, "sums": sums.decode("ascii"), "sizes": sizes}


def layout(data, pin, maximum):
    require(0 < len(data) <= CONTROL_LIMIT)
    seal = json.loads(data)
    require(isinstance(seal, dict) and set(seal) == {"format", "sums", "sizes"}
            and seal["format"] == 1 and isinstance(seal["sizes"], dict))
    sums = seal["sums"].encode("ascii")
    hashes = parse_sums(sums, pin)
    del hashes["version.json"]
    sizes = seal["sizes"]
    require(set(sizes) == set(hashes)
            and all(type(n) is int and n > len(AGE) for n in sizes.values())
            and sizes["indice.age"] <= 32768)
    require(sum(sizes.values()) <= maximum, "La copia supera el límite local de descarga o el espacio libre.")
    return sums, hashes, sizes


def part_name(name, offset):
    return name + "/" + f"{offset // PART:08d}"


class Client:
    def __init__(self, cfg, profile, pin, tmp):
        self.binary = shutil.which("aws", path="/usr/local/bin:/usr/bin:/bin")
        require(self.binary, "Instala AWS CLI v2 en el equipo.")
        self.tmp = tmp
        self.options = {}
        self.group = None
        if os.getuid() == 0:
            operator = pwd.getpwnam("fila-s3")
            service = pwd.getpwnam("fila")
            require(operator.pw_uid not in (0, service.pw_uid)
                    and operator.pw_gid not in (0, service.pw_gid),
                    "Configura un usuario y grupo exclusivos para fila-s3.")
            self.options = dict(user=operator.pw_uid, group=operator.pw_gid, extra_groups=[])
            self.group = operator.pw_gid
            os.chown(tmp, 0, self.group)
            tmp.chmod(0o710)
        home = tmp / "home"
        home.mkdir(mode=0o700)
        if self.group is not None:
            os.chown(home, operator.pw_uid, self.group)
        self.stage("credentials", profile)
        self.stage("config", b"[default]\ns3 =\n    addressing_style = path\n")
        self.env = {
            "PATH": "/usr/local/bin:/usr/bin:/bin", "HOME": str(home), "LC_ALL": "C",
            "AWS_CONFIG_FILE": str(tmp / "config"), "AWS_SHARED_CREDENTIALS_FILE": str(tmp / "credentials"),
            "AWS_EC2_METADATA_DISABLED": "true", "AWS_CLI_AUTO_PROMPT": "off",
            "AWS_RETRY_MODE": "standard", "AWS_MAX_ATTEMPTS": "3", "AWS_PAGER": "",
        }
        self.options_cli = ["--endpoint-url", cfg["endpoint"], "--region", cfg["region"],
                            "--bucket", cfg["bucket"], "--no-cli-pager", "--output", "json",
                            "--cli-connect-timeout", "15", "--cli-read-timeout", "180"]
        self.prefix = cfg["prefix"] + "/v1/" + pin + "/"

    def stage(self, name, data):
        file = self.tmp / name
        write(file, data)
        if self.group is not None:
            os.chown(file, 0, self.group)
            file.chmod(0o640)
        return file

    def request(self, operation, name, *args):
        p = subprocess.run([self.binary, "s3api", operation, *self.options_cli, "--key",
                            self.prefix + name, *args], env=self.env, cwd="/", stdin=NULL,
                           stdout=subprocess.PIPE, stderr=NULL, timeout=900, **self.options)
        if p.returncode:
            return None
        data = json.loads(p.stdout or b"{}")
        require(isinstance(data, dict))
        return data

    def head(self, name):
        return self.request("head-object", name, "--checksum-mode", "ENABLED")

    def upload(self, name, data):
        checksum = base64.b64encode(hashlib.sha256(data).digest()).decode("ascii")
        remote = self.head(name)
        if remote is None:
            part = self.stage("part", data)
            try:
                # A timed-out PUT can already have committed. HEAD is authoritative
                # for retries and destinations with no ListBucket permission.
                self.request("put-object", name, "--body", str(part), "--checksum-sha256",
                             checksum, "--if-none-match", "*")
            finally:
                part.unlink()
            remote = self.head(name)
        require(remote and remote.get("ContentLength") == len(data)
                and remote.get("ChecksumSHA256") == checksum,
                "S3 no confirmó el tamaño y SHA-256. Revisa permisos, destino y compatibilidad.")

    def download(self, name, maximum):
        require(not self.options, "La descarga requiere una cuenta de recuperación sin privilegios.")
        meta = self.head(name)
        require(meta and type(meta.get("ContentLength")) is int and 0 < meta["ContentLength"] <= maximum,
                "No se encontró el objeto esperado o el tamaño no es válido.")
        path = self.tmp / "download"
        result = self.request("get-object", name, "--checksum-mode", "ENABLED", str(path))
        require(result is not None and protected(path, limit=maximum) == meta["ContentLength"],
                "No se pudo descargar el objeto de la copia.")
        data = path.read_bytes()
        path.unlink()
        require(meta.get("ChecksumSHA256") == base64.b64encode(hashlib.sha256(data).digest()).decode("ascii"),
                "La suma del objeto descargado difiere de la del servidor.")
        return data


def send(client, root, seal, pin):
    control = encode(seal)
    _, hashes, sizes = layout(control, pin, sum(seal["sizes"].values()))
    for name in hashes:
        checksum = hashlib.sha256()
        with (root / name).open("rb") as file:
            for offset in range(0, sizes[name], PART):
                chunk = file.read(PART)
                require(len(chunk) == min(PART, sizes[name] - offset))
                checksum.update(chunk)
                client.upload(part_name(name, offset), chunk)
            require(not file.read(1) and checksum.hexdigest() == hashes[name])
    # A partial upload must never be discoverable as a complete backup.
    client.upload(SEAL, control)


def receive(client, dest, pin, maximum):
    protected(dest.parent, folder=True)
    require(not os.path.lexists(dest), "Usa un destino nuevo en una carpeta privada.")
    free = shutil.disk_usage(dest.parent).free - 2 * PART
    sums, hashes, sizes = layout(client.download(SEAL, CONTROL_LIMIT), pin, min(maximum, free))
    dest.mkdir(mode=0o700)
    try:
        with tempfile.TemporaryDirectory(dir=dest, prefix=".descarga-") as directory:
            stage = Path(directory)
            for name, expected in hashes.items():
                checksum = hashlib.sha256()
                with (stage / name).open("xb") as file:
                    for offset in range(0, sizes[name], PART):
                        count = min(PART, sizes[name] - offset)
                        data = client.download(part_name(name, offset), count)
                        require(len(data) == count)
                        checksum.update(data)
                        file.write(data)
                    file.flush()
                    os.fsync(file.fileno())
                require(checksum.hexdigest() == expected, "La copia recompuesta no coincide con la original.")
            write(stage / "SHA256SUMS", sums)
            sync(stage)
            stage.rename(dest / "completa")
            sync(dest)
    except BaseException:
        with contextlib.suppress(OSError):
            dest.rmdir()
        raise
    print("Copia cifrada descargada en", dest / "completa", flush=True)


def report(pin, state):
    # Reports are scoped to the latest *local* backup. Replaying a historical
    # transfer cannot relabel a newer one. The API also compares fingerprints.
    try:
        protected(REPORT, folder=True, report=True)
        path = REPORT / "ultima.json"
        protected(path, limit=2048, report=True)
        if json.loads(path.read_bytes()).get("fingerprint") == pin:
            atomic(REPORT / "externa.json", {"fingerprint": pin, "at": int(time.time()), "state": state},
                   pwd.getpwnam("fila").pw_gid)
    except (OSError, KeyError, ValueError, Refused):
        print("No se pudo registrar el estado del archivo externo.", file=sys.stderr)


def transfer(folder, cfg, enabled, queue):
    pin = fingerprint(folder)
    destination = digest(encode({k: v for k, v in cfg.items() if k != "desde_utc"}))
    marker = folder / "archivo-s3.json"
    if queue and os.path.lexists(marker):
        protected(marker, limit=1024)
        receipt = json.loads(marker.read_bytes())
        require(receipt.get("fingerprint") == pin, "La huella local difiere del envío anterior.")
        if receipt.get("destination") == destination:
            return False
        raise Refused("El lote ya se envió a otro destino. Revisa desde_utc o selecciona el lote manualmente.")
    print("Lote", folder.name, "· SHA-256", pin, flush=True)
    if enabled:
        report(pin, "running")
    try:
        seal = package(folder, pin)
        if not enabled:
            print("Preparada la copia local. Sin envío.")
            return True
        with tempfile.TemporaryDirectory(dir="/run", prefix="fila-archivo-") as tmp:
            client = Client(cfg, credentials(CONFIG), pin, Path(tmp))
            send(client, folder / "completa", seal, pin)
        atomic(marker, {"destination": destination, "fingerprint": pin, "at": int(time.time())})
        report(pin, "complete")
        print("Archivo externo confirmado.", flush=True)
    except BaseException:
        if enabled:
            report(pin, "failed")
        raise
    return True


def uploads(args):
    require(os.getuid() == 0, "La copia del servidor requiere el operador de mantenimiento.")
    require(not os.path.lexists(MAINTENANCE), "Espera a que termine el mantenimiento.")
    protected(STORE, folder=True)
    cfg = settings(CONFIG)
    # A separate lock prevents duplicate uploads without holding the deployment
    # lock, so an unavailable provider cannot prevent the next local backup.
    fd = os.open(LOCK, os.O_CREAT | os.O_RDWR | os.O_NOFOLLOW, 0o600)
    try:
        try:
            fcntl.flock(fd, fcntl.LOCK_NB | fcntl.LOCK_EX)
        except BlockingIOError:
            raise Refused("Hay otra transferencia de copias activa.") from None
        if args.action == "subir":
            require(re.fullmatch(LOT, args.lote), "Indica el identificador de un lote de Linux.")
            transfer(STORE / args.lote, cfg, args.enviar, False)
            return
        failures = count = 0
        for folder in sorted(STORE.iterdir(), reverse=True):
            if not re.fullmatch(LOT, folder.name) or folder.name[:16] < cfg["desde_utc"]:
                continue
            if count + failures >= 3 or os.path.lexists(MAINTENANCE):
                break
            try:
                protected(folder, folder=True)
                if not os.path.lexists(folder / "completa"):
                    continue
                count += int(transfer(folder, cfg, args.enviar, True))
            except Exception as error:
                failures += 1
                print(folder.name, str(error) if isinstance(error, Refused) else
                      "No se completó el envío del lote.", file=sys.stderr)
        require(not failures, "Hay lotes pendientes. Revisa las copias y el destino.")
        if not count:
            print("Sin copias pendientes desde la fecha configurada.")
    finally:
        os.close(fd)


def interrupted(*_):
    raise KeyboardInterrupt()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="action", required=True)
    single = sub.add_parser("subir", help="Seleccionar un lote local concreto")
    single.add_argument("lote", help="Identificador del directorio en /var/backups/fila")
    batch = sub.add_parser("pendientes", help="Seleccionar hasta tres lotes nuevos desde la fecha UTC")
    for action in (single, batch):
        action.add_argument("--enviar", action="store_true", help="Autorizar el envío al destino configurado")
    get = sub.add_parser("descargar", help="Descargar una copia cifrada por su huella")
    get.add_argument("--ajustes", type=Path, required=True, help="Carpeta privada de solo lectura para S3")
    get.add_argument("--huella", required=True, help="SHA-256 de SHA256SUMS guardado por separado")
    get.add_argument("--destino", type=Path, required=True, help="Directorio nuevo en una carpeta privada")
    get.add_argument("--max-gib", type=int, default=32, help="Límite total de descarga en GiB")
    args = parser.parse_args()
    require(sys.platform == "linux" and sys.version_info >= (3, 10)
            and sys.flags.isolated, "Usa /usr/bin/python3 -I -B en Linux con Python 3.10 o posterior.")
    os.umask(0o077)
    signal.signal(signal.SIGTERM, interrupted)
    signal.signal(signal.SIGHUP, interrupted)
    if args.action != "descargar":
        uploads(args)
        return
    require(os.getuid() != 0 and re.fullmatch(HASH, args.huella) and 1 <= args.max_gib <= 65536,
            "Usa una cuenta sin privilegios, una huella de 64 caracteres y un límite de descarga válido.")
    directory = args.ajustes.absolute()
    dest = args.destino.absolute()
    require(not dest.is_relative_to(directory), "Descarga la copia fuera de la carpeta de credenciales.")
    with tempfile.TemporaryDirectory() as tmp:
        client = Client(settings(directory), credentials(directory), args.huella, Path(tmp))
        receive(client, dest, args.huella, args.max_gib * 1024**3)


if __name__ == "__main__":
    try:
        main()
    except (Exception, KeyboardInterrupt) as error:
        print(str(error) if isinstance(error, Refused) else
              "Operación incompleta. Revisa los permisos, el destino, el cliente y el espacio disponible.",
              file=sys.stderr)
        sys.exit(1)
