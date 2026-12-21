"""Run the actual extracted macOS package on disposable loopback-only profiles."""
import json
from pathlib import Path
import socket
import sqlite3
import subprocess
import sys
import tempfile
import time
import urllib.request


def workflows(mode, dbpath):
    import urllib.request as web, http.cookiejar as jar, sqlite3, json, base64, time, struct, hmac, secrets, hashlib
    base = 'http://localhost:3275'
    cj = jar.CookieJar()
    agent = web.build_opener(web.HTTPCookieProcessor(cj), web.ProxyHandler({}))

    def fetch(path, body=None):
        r = agent.open(web.Request(base + '/api/' + path, data=json.dumps(body).encode() if body else None, headers={'content-type': 'application/json', 'x-fila-client': 'web', 'Origin': base}), timeout=110)
        assert r.headers.get('x-fila-origin') == 'KSI-FILA-C62D-47E3'
        return json.loads(r.read())
    with sqlite3.connect(dbpath.as_uri() + '?mode=ro', uri=True) as db:
        assert db.execute('select count(*) from account').fetchone()[0] == 0
        assert fetch('auth/status')['first']
        assert 'KSI-FILA-76AF-1D23' in agent.open(base + '/').read().decode()
        for asset in ('/icon.svg', '/manifest.webmanifest','/recogida'):
            with agent.open(base + asset) as response:
                assert response.status == 200 and response.read()
        email = 'central@example.invalid'
        s = fetch('auth/start', {'email': email})
        assert db.execute("select count(*) from auth_flow where kind='setup' and owner=?", (email,)).fetchone()[0] == 1
        k = base64.b32decode(s['secret'])
        t = int(time.time()) // 30
        b = hmac.digest(k, struct.pack('>Q', t), 'sha1')
        ix = b[-1] & 15
        code = str((int.from_bytes(b[ix:ix + 4], 'big') & 2147483647) % 1000000).zfill(6)
        pwd = secrets.token_urlsafe(27)
        user = fetch('auth/register', dict(email=email, name='Administración Filà', ticket=s['ticket'], code=code, password=pwd))
        assert len(user['codes']) == 6 and fetch('auth/status')['active']
        if mode == 'local':
            assert fetch('demo')['orgs'] == []
            assert fetch('auth/status')['local']
            fetch('organizations', dict(org='cabila-piloto', label='Cábila del piloto', sample=False, starts='2026-09-01', ends='2027-08-31'))
            org = fetch('demo')['orgs'][0]
            assert org['org'] == 'cabila-piloto' and (not org['rights']['tpv'])
            d = fetch('demo/cabila-piloto/' + str(org['active']))
            assert not d['members'] and (not d['items'])
            assert fetch('auth/logout', dict(logout=True))['ok']
            print('Piloto limpio, primera alta, segundo factor y primera cábila OK.')
            return
        assert len(fetch('demo')['orgs']) == 3

        def privacy(action, **kw):
            return fetch('privacy/lluna', dict(action=action, **kw))
        field = privacy('define', kind='text', label='Color de la camiseta', audience='self', days=60)['fields'][0]
        record = privacy('save', field=field['id'], subject=0, value='Azul', accepted=False)['records'][0]
        assert privacy('read', id=record['id'])['details']['value'] == 'Azul'
        assert privacy('export')['details']['records'][0]['value'] == 'Azul'
        assert not privacy('withdraw', id=record['id'])['records']
        print('Campo privado, consulta, exportación y retirada OK.')
        assert db.execute('select count(*) from account').fetchone()[0] == 1
        print('Alta temporal, segundo factor, cookies y marcas API y HTML OK.')
        board = fetch('platform')
        assert board['members'] == 500
        result = fetch('platform/backup', {'action': 'create'})
        assert fetch('platform/backup', dict(action='verify', id=result['id']))['ok']
        assert fetch('platform/backup', dict(action='restore', id=result['id'], password=pwd))['file'].startswith('restaurada-')
        import uuid
        path = 'lluna/' + str(next((o['active'] for o in fetch('demo')['orgs'] if o['org'] == 'lluna')))

        def read():
            return fetch('demo/' + path)

        def bill(**change):
            return fetch('billing/' + path, dict(revision=read()['revision'], change=change))
        fetch('demo/' + path, dict(action='enrol', people=[['Teresa Ejemplo', False], ['Marc Ejemplo', True]], due=30000, award=150))
        h = read()['fees'][-1]['household']
        for method, cents in [('Efectivo', 5000), ('Domiciliación', 10000), ('TPV', 15000)]:
            receipt = fetch('demo/' + path, dict(action='payment', key=str(uuid.uuid4()), member=h, method=method, cents=cents))
            if method == 'Domiciliación':
                ref = receipt['reference']
        d = read()
        assert d['fees'][-1]['balance'] == 0 and d['fees'][-1]['paid'] == 20000
        assert next((x for x in d['billing']['quotes'] if x['household'] == h))['pending'] == 10000
        bill(action='account', account=dict(label='Pruebas', holder='Socios & Familia', iban='ES9121000418450200051332', identifier='ES37ZZZA00000000'))
        bill(action='confirm', reference=ref, reason='Prueba de confirmación manual')
        assert read()['fees'][-1]['balance'] == 150
        print('Cuota familiar de 300 €, bloqueo y confirmación de los 150 puntos OK.')

        def wallet(**change):
            return fetch('wallet/' + path, dict(revision=read()['revision'], change=change))
        rules = read()['purse']['rules']
        rules.update(reload='fixed', rate=2, transfer='family', pending='allow')
        wallet(action='rules', rules=rules)
        wallet(action='family', member=1, mode='mixed', until='')
        wallet(action='reload', member=1, method='TPV', cents=2000, package=0)
        assert read()['purse']['balances']['1']['total'] == 40
        token = fetch('wallet/' + path + '/1', {'request': True})['pass']
        assert fetch('check/lluna', {'pass': token})['paid'] == False
        card = fetch('pass/' + path + '/1', {'request': True})
        assert card['pass'] == read()['members'][0]['pass'] and card['pass'] != token
        for url in card['icons']:
            assert agent.open(base + url).read().startswith(b'\x89PNG')
        import urllib.error
        for kind in ['apple', 'google']:
            try:
                agent.open(web.Request(base + '/passes', data=json.dumps(dict(kind=kind, member=1, org='lluna', yr=read()['season']['yr'])).encode(), headers={'content-type': 'application/json', 'x-fila-client': 'web', 'Origin': base}))
                raise Exception('Emisor configurado de forma inesperada')
            except urllib.error.HTTPError as ex:
                assert ex.code == 422 and 'Wallet' in json.load(ex)['error'], ex.code
        print('Puntos, QR temporal, iconos y bloqueo de emisión sin credenciales verificados por HTTP.')

        def post(module, **change):
            return fetch(module + '/' + path, dict(revision=read()['revision'], change=change))
        post('pos', action='open', site='main', cents=2000)
        rule = read()['pos']['config']['rules']['*/']
        rule.update(kitchen=True, mobile=True, points=True, card=True, cash=True)
        post('pos', action='rules', site='*', meeting='', rule=rule)
        for sku, zone, allergens, price in [('bocata', 'Plancha', 'Gluten', 500), ('agua', 'Barra', '', 150)]:
            post('inventory', action='spec', sku=sku, price=price, pack=1, minimum=2, cost=65, zone=zone, allergens=allergens, controlled=True, recipe={})
        ticket = fetch('demo/' + path, dict(action='sale', key=str(uuid.uuid4()), cart={'bocata': 1, 'agua': 1}, site='main', **{'pass': card['pass']}, options=dict(method='Efectivo', applied={'bocata': 2, 'agua': 1}, expected=250, expected_points=3, mobile=False, meeting='', place='Mesa 4', note='Sin tomate')))
        assert ticket['ticket'] == 1
        assert read()['pos']['tills'][0]['expected'] == 2250
        assert len(read()['pos']['jobs']) == 2
        assert fetch('board/lluna') == {'orders': [[1, 'working']]}
        for status in ('working', 'ready'):
            post('pos', action='step', id=read()['pos']['tickets'][0]['id'], zone='Barra', status=status, note='')
        assert fetch('board/lluna')['orders'] == [[1, 'working']]
        print('Caja, cobro de 3 puntos y 2,50 €, comandas y pantalla de recogida OK')
        post('visitors', action='policy', guests=dict(rate=2, cap=10000, web=True, age='block', verify_hours=12))
        guest = fetch('visitor/lluna', dict(cents=1000, key=str(uuid.uuid4())))
        ticket = post('visitors', action='lookup', **{'pass': guest['pass']})
        assert ticket['pass'] == guest['pass'] and ticket['balance'] == 20
        fetch('demo/' + path, dict(action='sale', key=str(uuid.uuid4()), cart={'agua': 1}, **{'pass': ticket['pass']}))
        assert fetch('visitor/lluna', {'pass': guest['pass']})['balance'] == 19
        assert 'Filà' in agent.open(base + '/invitado?cabila=lluna').read().decode()
        print('Compra, consulta, venta y saldo de invitado por web OK')
        me = read()['shifts']['me']
        now = int(time.time())
        post('shifts', action='limit', role='cajero', uid=me, limited=True)
        assert read()['rights']['settings'] and (not read()['rights']['cash'])
        shift = post('shifts', action='create', role='cajero', uid=me, begins=now - 300, ends=now + 3000, site='main', meeting='')
        assert read()['rights']['cash']
        for enter in (True, False):
            post('shifts', action='clock', id=shift['id'], enter=enter)
        assert read()['rights']['admin'] and (not read()['rights']['cash'])
        post('shifts', action='limit', uid=me, role='cajero', limited=False)
        post('shifts', action='create', role='camarero', uid='', begins=now + 4000, ends=now + 14800, site='main', meeting='')
        post('shifts', action='create', role='acceso', uid=me, begins=now + 17000, ends=now + 25500, site='', meeting='')
        print('Turnos, vacantes, permisos de caja y fichajes OK')
        post('finance', action='sync')
        before = read()['finance']
        assert not before['delta']
        post('finance', action='sync')
        assert read()['finance']['entries'] == before['entries']
        post('finance', action='post', debit='572', credit='741', cents=30000, label='Patrocinio')
        post('finance', action='budget', code='741', cents=45000)
        post('finance', action='post', debit='629', credit='570', cents=3500, label='Decoración')
        book = read()['finance']
        assert sum(book['summary'].values()) == 0 and book['summary']['741'] == -30000 and (book['summary']['629'] == 3500)
        assert book['summary']['701'] == -250 and book['summary']['702'] <= -1000
        print('Diario cuadrado, importación única, venta mixta, patrocinio y gastos OK')
        post('messages', action='template', title='Asamblea', body='Nos vemos en la cábila.')
        post('messages', action='preferences', channels=['inbox', 'email'], phone='')
        post('messages', action='publish', segment='admin', channels=['inbox', 'email', 'sms'], title='Cierre de temporada', body='Ya puedes consultar el informe de la asamblea en Tesorería.', due=0, automatic=False)
        letter = fetch('messages/' + path)[0]
        assert letter[5] == 'inbox' and len(read()['messages']['stats']) == 2
        post('messages', action='seen', id=letter[0])
        post('messages', action='publish', segment='all', channels=['inbox'], title='Encuentro en la cábila', body='El sábado abrimos a las 12 h. Recuerda traer tu carnet para el acceso.', due=0, automatic=False)
        assert len(fetch('messages/' + path)) == 2
        print('Buzón, consentimiento por canal y lectura OK, sin envíos externos.')
        post('offline', action='policy', meeting='', rule=dict(mode='reserve', cap=10))
        dev = str(uuid.uuid4())
        hold = post('offline', action='reserve', site='main', meeting='', points=6, device=dev, pin='', **{'pass': card['pass']})
        fp = base64.urlsafe_b64encode(hashlib.sha256(card['pass'].encode()).digest()).decode().rstrip('=')
        sale = dict(id=str(uuid.uuid4()), site='main', meeting='', points=2, device=dev, hold=hold['id'], fingerprint=fp, cart={'agua': 2})
        assert post('offline', action='sync', sale=sale)['points'] == 2
        assert post('offline', action='sync', sale=sale)['repeated']
        assert not read()['offline']['holds']
        print('Reserva de 6 puntos, canje de 2 y sincronización sin duplicar, OK')
        from bank_files import bank_files
        bank_files(fetch, path, bill, read)
        from checkout import test_checkout
        test_checkout(fetch, path, bill, read)
        assert fetch('auth/logout', dict(logout=True))['ok']
        print('Panel, copia cifrada, verificación y recuperación por HTTP correctos')


def test_mode(app, profile, mode):
    env = {"PATH": "/usr/bin:/bin:/usr/sbin:/sbin", "FILA_CHECK_SECONDS": "28" if mode == "demo" else "18",
           "HOME": str(profile), "TMPDIR": str(profile)}
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
    p = subprocess.Popen([app, "--check", mode, profile], env=env)
    try:
        for _ in range(160):
            if p.poll() is not None:
                raise RuntimeError("Cierre prematuro")
            try:
                with opener.open("http://127.0.0.1:3275/api/health",timeout=1) as r:
                    assert json.load(r)["mode"] == mode
                    break
            except OSError:
                time.sleep(.15)
        else:
            raise TimeoutError("Tiempo agotado")
        root = profile / ("Demo" if mode == "demo" else "Piloto")
        dbpath = root / ("fila-demo.sqlite" if mode == "demo" else "fila.sqlite")
        with sqlite3.connect(dbpath.as_uri() + "?mode=ro", uri=True) as db:
            assert db.execute("select count(*) from account").fetchone()[0] == 0
            assert db.execute("select count(*) from demo_member").fetchone()[0] == (500 if mode == "demo" else 0)
        workflows(mode, dbpath)
    finally:
        assert p.wait(timeout=65) == 0
        for port in (4275,3275):
            with socket.socket() as sock:
                assert sock.connect_ex(("127.0.0.1",port)) != 0


if __name__ == "__main__":
    if len(sys.argv) != 2 or not __debug__:
        sys.exit("Uso: python3 packaging/macos/smoke.py ruta-al-paquete.pkg")
    with tempfile.TemporaryDirectory(prefix="Filà prueba ") as path:
        root = Path(path)
        subprocess.run(["pkgutil","--expand-full",sys.argv[1],root/"pkg"],check=True)
        app = root/"pkg/Payload/Fila.app"
        subprocess.run(["codesign","--verify","--deep","--strict",app],check=True)
        for mode in ("local","demo"):
            test_mode(app/"Contents/MacOS/Fila",root/"Datos privados",mode)
        assert (root/"Datos privados/Demo/fila.key").read_bytes() != (root/"Datos privados/Piloto/fila.key").read_bytes()
        subprocess.run(["codesign", "--verify", "--deep", "--strict", app], check=True)
        print("Firma válida también después de servir la web. Separación de claves y cierre verificados.")
