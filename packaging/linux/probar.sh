#!/bin/sh
# For disposable, network-isolated Linux test containers only.
set -eu
cd /release
uname -m
head -1 /etc/os-release
sha256sum -c Fila-*.run.sha256
sh Fila-*.run --destino "/tmp/Filà prueba"
cd "/tmp/Filà prueba"
./fila iniciar >/tmp/server.log 2>&1 &
pid=$!
trap 'kill "$pid" 2>/dev/null || true; cat /tmp/server.log' EXIT
./bin/node --input-type=module -e '
  for(let i=0;i<120;i++){
    try {
      const r=await fetch("http://127.0.0.1:3275/api/health");
      if ((await r.json()).mode==="local") {
        const html=await (await fetch("http://127.0.0.1:3275/")).text();
        if(html.includes("KSI-FILA-76AF-1D23")) process.exit(0);
      }
    } catch {}
    await new Promise(resolve=>setTimeout(resolve,250));
  }
  process.exit(1);'
kill -TERM "$pid"
wait "$pid"
trap - EXIT
cat /tmp/server.log
test -s "$HOME/.local/share/fila/local/fila.sqlite"
echo 'Servidor y página principal correctos.'
