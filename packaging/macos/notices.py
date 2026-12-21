"""Collect notices for the bundled runtimes without copying the build paths."""
from pathlib import Path
import json,sys,subprocess
dest=Path(sys.argv[1])
root=Path(sys.argv[2]).resolve()
notices=[]
seen=set()
def item(name, version, license, folder):
    if (name,version) in seen: return
    seen.add((name,version))
    notices.append(f"\n{name} {version} · {license or ''}\n")
    for p in sorted(folder.iterdir()):
        if p.is_file() and p.name.lower().startswith(('license','licence','copying','notice','copyright','ofl.')) and p.suffix not in ['.js','.ts']:
            notices.append(p.read_text(errors='replace')+'\n')
data=json.loads(subprocess.check_output(['cargo','metadata','--locked','--offline','--format-version','1','--filter-platform',sys.argv[3] if len(sys.argv)>3 else 'aarch64-apple-darwin']))
for dep in data['packages']:
    if dep['name']!='fila-api':
        item(dep['name'],dep['version'],dep.get('license'),Path(dep['manifest_path']).parent)
for p in Path('web/node_modules').rglob('package.json'):
    manifest=json.loads(p.read_bytes())
    if manifest.get('name') and manifest.get('version'):
        item(manifest['name'],manifest['version'],manifest.get('license'),p.parent)
(dest/'Dependencias.txt').write_text('Filà · Componentes y avisos de terceros\n'+''.join(notices))
for p in (dest/'web').rglob('*'):
    if p.is_file() and p.suffix in ('.js','.json','.map','.html','.mjs','.txt','.rsc'):
        data=p.read_bytes()
        new=data.replace(str(root).encode(),b'/build/web').replace(str(Path.home()).encode(),b'/build')
        if new!=data:p.write_bytes(new)
