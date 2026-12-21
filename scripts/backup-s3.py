"""Prepare an upload of a specific encrypted .fila backup. Dry run by default."""
import argparse
import base64
import hashlib
import re
import subprocess
import sys
import uuid
from pathlib import Path
from urllib.parse import urlparse


def prepare(path, bucket, endpoint):
    if not re.fullmatch(r"[a-z0-9][a-z0-9-]{1,61}[a-z0-9]", bucket):
        raise ValueError("Nombre de depósito inválido.")
    if (path.parent.parent.name != "copias" or path.suffix != ".fila" or
            any(p.is_symlink() for p in (path, path.parent, path.parent.parent)) or
            not path.is_file() or path.stat().st_size > 256 * 1024 * 1024):
        raise ValueError("Selecciona una copia cifrada en el directorio de copias.")
    instance, identifier = str(uuid.UUID(path.parent.name)), str(uuid.UUID(path.stem))
    if instance != path.parent.name or identifier != path.stem:
        raise ValueError("Los identificadores deben corresponder al archivo original.")
    content = path.read_bytes()
    if len(content) < 1024 or not re.fullmatch(rb"[A-Za-z0-9_-]+", content):
        raise ValueError("Formato de copia no reconocido.")
    checksum = base64.b64encode(hashlib.sha256(content).digest()).decode()
    key = f"fila/{instance}/{identifier}.fila"
    command = ["aws", "s3api", "put-object", "--bucket", bucket, "--key", key,
               "--body", str(path.resolve()), "--checksum-sha256", checksum,
               "--if-none-match", "*", "--no-cli-pager"]
    if endpoint:
        parsed = urlparse(endpoint)
        if (parsed.scheme != "https" or not parsed.hostname or parsed.username is not None
                or parsed.password is not None or parsed.query or parsed.fragment):
            raise ValueError("El destino debe usar HTTPS sin credenciales en la URL.")
        command.extend(["--endpoint-url", endpoint])
    return key, command


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("backup", type=Path)
    parser.add_argument("bucket")
    parser.add_argument("--endpoint")
    parser.add_argument("--send", action="store_true")
    args = parser.parse_args()
    try:
        key, command = prepare(args.backup, args.bucket, args.endpoint)
    except (ValueError, OSError) as exc:
        sys.exit(str(exc))
    print(f"s3://{args.bucket}/{key}")
    if args.send:
        subprocess.run(command, check=True)
    else:
        print("Simulación. No se ha enviado ningún archivo.")
