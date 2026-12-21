"""Run in an isolated amd64 Linux environment, never on a user's profile."""
import os
from pathlib import Path
import platform
import signal
import socket
import sqlite3
import subprocess
import sys
import tempfile
import time
import json
import urllib.request

sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"macos"))
from smoke import workflows


def run(cmd, ok=True, **kwargs):
    result=subprocess.run(cmd,timeout=60,**kwargs)
    assert (result.returncode==0)==ok,(cmd,result.returncode)
    return result


def launch(binary,mode,home,repeat=False):
    env={**os.environ,"FILA_HOME":str(home)}
    p=subprocess.Popen([binary,"iniciar"],env=env)
    try:
        for i in range(250):
            assert p.poll() is None
            try:
                with urllib.request.urlopen("http://127.0.0.1:3275/api/health",timeout=3) as r:
                    assert json.load(r)["mode"]==mode
                    break
            except OSError:
                time.sleep(.25)
        else:
            raise TimeoutError("Inicio")
        db=home/mode/"fila.sqlite"
        assert db.exists() and db.parent.stat().st_mode & 0o077==0
        with sqlite3.connect(db.as_uri()+"?mode=ro",uri=True) as conn:
            assert conn.execute("pragma integrity_check").fetchone()==("ok",)
            assert not conn.execute("pragma foreign_key_check").fetchall()
            assert conn.execute("select count(*) from account").fetchone()==(int(repeat),)
        if not repeat:
            run([binary,"demo"],env=env,ok=False)
            workflows(mode,db)
    finally:
        if p.poll() is None:
            p.send_signal(signal.SIGTERM)
        assert p.wait(timeout=20)==0
    for port in (4275,3275):
        with socket.socket() as sock:
            assert sock.connect_ex(("127.0.0.1",port))!=0
    print("Cierre y puertos correctos",mode,repeat)


def main(package):
    assert __debug__ and platform.system()=="Linux" and platform.machine()=="x86_64"
    for var in ("FILA_DATABASE_URL","FILA_DEMO_DATABASE_URL"):
        assert not os.getenv(var)
    with tempfile.TemporaryDirectory(prefix="Filà prueba ") as path:
        root=Path(path)
        os.environ["HOME"]=str(root)
        run(["sh",package,"--comprobar"])
        assert not (root/".local").exists()
        damaged=root/"truncado.run"
        damaged.write_bytes(package.read_bytes()[:8192])
        run(["sh",damaged,"--comprobar"],ok=False)
        run(["sh",package])
        binary=root/".local/opt/fila-0.15.19/fila"
        assert binary.is_file()
        run(["sh",package],ok=False)
        data=root/"Carpeta privada"
        launch(binary,"local",data)
        assert not (data/"demo").exists()
        launch(binary,"local",data,True)
        print("Instalación, perfil de producción y reinicio verificados en Linux x86-64.")


if __name__=="__main__":
    main(Path(sys.argv[1]).resolve())
