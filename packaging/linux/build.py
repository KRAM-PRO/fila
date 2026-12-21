"""Assemble the offline amd64 user installer from already built, trusted inputs."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import tempfile

BASE = Path(__file__).resolve().parent
PROJECT = BASE.parents[1]
VERSION = "0.15.44"
TARGET = "x86_64-unknown-linux-musl"


def put(source, path, mode=0o644):
    shutil.copyfile(source, path)
    path.chmod(mode)


def build(dest, opt):
    bin_dir = dest / 'bin'
    bin_dir.mkdir()
    for name in ['fila-device', 'fila-api', 'fila-read']:
        src = opt.rust / name
        with src.open('rb') as exe:
            header = exe.read(20)
        if header[:6] != b'\x7fELF\x02\x01' or header[18:20] != b'\x3e\x00':
            raise ValueError(f"{name} debe ser ELF x86-64")
        put(src, bin_dir / ('fila-ocr' if name == 'fila-read' else name), 0o755)
    put(BASE / "fila", dest / "fila", 0o755)
    put(BASE / "node", bin_dir / "node", 0o755)
    for name in ['servidor.mjs', 'desplegar.py', 'recuperar.py', 'archivo_s3.py', 'fila-s3.service', 'fila-s3.timer', 'fila-copia.service', 'fila-copia.timer', 'comprobar.mjs', 'fila.service', 'nginx.conf', 'cabila.conf',
                 'fila-canales.service', 'fila-canales.timer', 'fila-equipo@.service']:
        put(BASE / name, dest / name)
    for src, name in [('usr/local/bin/node', 'node-musl'),
                      ('lib/ld-musl-x86_64.so.1', 'ld-musl-x86_64.so.1'),
                      ('usr/lib/libgcc_s.so.1', 'libgcc_s.so.1'),
                      ('usr/lib/libstdc++.so.6.0.34', 'libstdc++.so.6')]:
        put(opt.runtime / src, bin_dir / name, 0o755)
    put(opt.runtime / 'usr/local/LICENSE', dest / 'Node-LICENSE.txt')
    for file in ['musl-COPYRIGHT','GCC-COPYING.RUNTIME','GCC-COPYING3','OpenSSL-LICENSE.txt']:
        put(opt.licenses / file, dest / file)
    (dest / "VERSION").write_text(VERSION+"\n")
    for file, name in [('LICENSE','LICENSE'),('docs/produccion.md','produccion.md'),
                       ('scripts/apple-wallet.mjs','apple-wallet.mjs'),
                       ('web/lib/google-wallet.mjs','google-wallet.mjs'),
                       ('scripts/channels.mjs','canales.mjs'),('scripts/twilio.mjs','twilio.mjs'),
                       ('docs/bancos.md','bancos.md'),
                       ('docs/linux.md','linux.md'),('docs/terceros.md','Componentes.md')]:
        put(PROJECT / file, dest / name)
    push = PROJECT / 'scripts/push'
    (dest / 'push').mkdir()
    for name in ['driver.mjs', 'generate.mjs', 'package.json', 'package-lock.json']:
        put(push / name, dest / 'push' / name)
    # Copy only the packages declared in the dedicated worker lockfile.
    for name in json.loads((push / 'package-lock.json').read_text())['packages']:
        if not name: continue
        if not name.startswith('node_modules/') or '..' in Path(name).parts:
            raise ValueError('Ruta de dependencia de Web Push no válida')
        shutil.copytree(push / name, dest / 'push' / name, symlinks=True,
                        ignore=shutil.ignore_patterns('node_modules', '.bin', '.git', '.env*', 'test', 'tests', 'examples', '*.pem', '*.key'))
    notices = dest / 'Componentes.md'
    notices.write_text(notices.read_text().replace('../web/public/', 'web/public/'))
    # Image optimisation is disabled for this deployment. The Rust API
    # normalises uploads. Do not copy native optional plugins from the host.
    ignore = shutil.ignore_patterns('*.node','*.dylib','*.so','*.so.*','sharp','@img',
                                    '.env*','.DS_Store','*.pem','*.key','*.p8','*.sqlite*','*.p12')
    web = dest / 'web'
    shutil.copytree(opt.web / '.next/standalone', web, ignore=ignore)
    shutil.copytree(opt.web / '.next/static', web / '.next/static',ignore=ignore)
    shutil.copytree(opt.web / 'public', web / 'public',ignore=ignore)
    subprocess.run([sys.executable, PROJECT / 'packaging/macos/notices.py',
                    dest, opt.web, TARGET], cwd=PROJECT, check=True)
    for path in dest.rglob('*'):
        if path.is_symlink() or path.suffix in ('.sqlite', '.key', '.pem', '.p8') or path.name.startswith('.env'):
            raise ValueError(path)
        if path.is_file() and str(Path.home()).encode() in path.read_bytes():
            raise ValueError('Ruta privada en '+str(path))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ('rust','runtime','licenses','web','out'):
        parser.add_argument('--'+name, required=True, type=lambda s:Path(s).resolve())
    opt=parser.parse_args()
    opt.out.mkdir(exist_ok=True,parents=True)
    with tempfile.TemporaryDirectory() as tmp:
        dest=Path(tmp)/'app'
        dest.mkdir()
        build(dest,opt)
        archive=Path(tmp)/'files.tar.gz'
        def portable(info):
            info.uname=info.gname=""
            info.uid=info.gid=0
            info.mtime=0
            info.mode = 0o755 if info.isdir() or info.mode & 0o100 else 0o644
            return info
        with tarfile.open(archive,mode="w:gz",compresslevel=5) as tf:
            tf.add(dest,arcname='.',filter=portable)
        body=archive.read_bytes()
        header=(BASE/'installer.sh').read_text()
        header=header.replace('@LINE@',str(header.count('\n')+1))
        header=header.replace('@VERSION@',VERSION).replace('@SHA256@',hashlib.sha256(body).hexdigest())
        installer=opt.out/f'Fila-{VERSION}-Linux-x86_64.run'
        installer.write_bytes(header.encode()+body)
        installer.chmod(0o755)
        digest=hashlib.sha256(installer.read_bytes()).hexdigest()
        installer.with_suffix('.run.sha256').write_text(f'{digest}  {installer.name}\n')
        print(installer.name, digest)


if __name__ == '__main__':
    main()
