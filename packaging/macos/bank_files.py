"""Exercise the local file workflow with entirely synthetic IBANs."""
import datetime as dt
import uuid
from xml.etree import ElementTree as ET

banks = {'0049': 'Santander', '0081': 'Sabadell', '0128': 'Bankinter', '0182': 'BBVA', '2100': 'CaixaBank', '2103': 'Unicaja', '3058': 'Cajamar'}


def dummy_iban(bank):
    branch = '0000'
    n = '0000000000'

    def check(v):
        d = 11 - sum((int(a) * b for a, b in zip(v, (1, 2, 4, 8, 5, 10, 9, 7, 3, 6)))) % 11
        return str({11: 0, 10: 1}.get(d, d))
    ccc = bank + branch + check('00' + bank + branch) + check(n) + n
    return f"ES{98 - int(ccc + '142800') % 97:02d}" + ccc


def statement(bank, cents, ref, today, credit=True):
    ident = bank + '0' * 14
    amount = abs(cents)
    left, right = (0, amount) if credit else (amount, 0)
    d = today.strftime('%y%m%d')
    short = ref if len(ref) <= 16 else ''
    note = 'TEST ' + (ref if not short else '')
    lines = [
        f"11{ident}{d}{d}2{left:014}9782{'FILA':<29}",
        f'22    0000{d}{d}01123{(2 if credit else 1)}{amount:014}0000000001            {short:16}',
        f'2301{note:<76}',
        f'33{ident}{int(not credit):05}{left:014}{int(credit):05}{right:014}2{right:014}978    ',
    ]
    assert all((len(s) == 80 for s in lines))
    return lines


def c43(lines):
    return '\r\n'.join(lines + ['88' + '9' * 18 + f'{len(lines):06}' + ' ' * 54])


def bank_files(fetch, path, bill, read):
    today = dt.datetime.now(dt.timezone.utc).date()

    def family(amount):
        fetch('demo/' + path, dict(action='enrol', people=[['Familia Prueba', False]], due=amount, award=150))
        h = read()['fees'][-1]['household']
        bill(action='mandate', mandate=dict(household=h, holder='Pruebas', iban=dummy_iban('0182'), reference='PRUEBA' + str(h), signed=str(today - dt.timedelta(days=45)), evidence='Simulación'))
        r = fetch('demo/' + path, dict(action='payment', key=str(uuid.uuid4()), member=h, method='Domiciliación', cents=amount))
        return r['reference']

    def prepare(account, refs):
        v = bill(action='batch', account=account, date=str(today), receipts=refs)
        root = ET.fromstring(v['xml'])
        assert root.findtext('.//{*}BtchBookg') == ('false' if len(refs) == 1 else 'true')
        assert [x.text for x in root.findall('.//{*}EndToEndId')] == refs
        bill(action='send', id=v['id'], send=True)
        return v['id']

    data = []
    for code, label in banks.items():
        bill(action='account', account=dict(label=label, holder='Pruebas', iban=dummy_iban(code), identifier='ES37ZZZA00000000'))
        acc = next((a[0] for a in read()['billing']['accounts'] if a[1] == label))
        ref = family(10000)
        prepare(acc, [ref])
        data += statement(code, 10000, ref, today)
    for replay in (False, True):
        v = bill(action='statement', text=c43(data), auto=True)
        print('Repetición' if replay else 'Multicuenta', v)
        assert v == ({'added': 0, 'duplicates': 7, 'matched': 0} if replay else {'added': 7, 'matched': 7, 'duplicates': 0})
    assert all((f['balance'] == 150 for f in read()['fees'][-7:]))
    refs = [family(4000), family(6000)]
    bill(action='booking', account=acc, booking='group')
    batch = prepare(acc, refs)
    v = bill(action='statement', text=c43(statement(code, 10000, batch, today)), auto=True)
    print('Apunte único de 100 euros para 40 y 60', v)
    assert v['matched'] == 0
    d = read()
    assert all((f['balance'] == 0 for f in d['fees'][-2:]))
    line, = [l[0] for l in d['billing']['lines'] if l[1] == acc and l[3] == 10000 and (batch in l[4]) and (not l[5])]
    bill(action='link_group', line=line, batch=batch, reason='Prueba de abono completo')
    assert all((f['balance'] == 150 for f in read()['fees'][-2:]))
    print('Siete entidades y un abono de dos familias conciliados en la demo.')
    xml = f"""<Document xmlns="urn:iso:std:iso:20022:tech:xsd:pain.002.001.10">
    <CstmrPmtStsRpt><GrpHdr><MsgId>DA-DEMO</MsgId><CreDtTm>{today}T10:00:00Z</CreDtTm></GrpHdr>
    <OrgnlGrpInfAndSts><OrgnlMsgId>{today}-DEV</OrgnlMsgId><OrgnlMsgNmId>pain.008.001.08</OrgnlMsgNmId>
    <OrgnlNbOfTxs>1</OrgnlNbOfTxs><OrgnlCtrlSum>40.00</OrgnlCtrlSum></OrgnlGrpInfAndSts>
    <OrgnlPmtInfAndSts><OrgnlPmtInfId>DEV</OrgnlPmtInfId>
    <TxInfAndSts><OrgnlEndToEndId>{refs[0]}</OrgnlEndToEndId><TxSts>RJCT</TxSts>
    <StsRsnInf><Rsn><Cd>AM04</Cd></Rsn></StsRsnInf>
    <OrgnlTxRef><Amt><InstdAmt Ccy="EUR">40.00</InstdAmt></Amt></OrgnlTxRef>
    </TxInfAndSts></OrgnlPmtInfAndSts></CstmrPmtStsRpt></Document>"""
    change = dict(action='bank_xml', text=xml, account=acc)
    review = bill(**change)
    assert review['rows'][0]['effect'] == 'return'
    assert all(f['balance'] == 150 for f in read()['fees'][-2:])
    bill(**change, approval=review['approval'], reason='Revisión de la devolución de prueba')
    assert [f['balance'] for f in read()['fees'][-2:]] == [0, 150]
    assert bill(**change)['duplicates'] == 1
    print('Devolución de 40 € aplicada una vez. Segundo saldo intacto.')
