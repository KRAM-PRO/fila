"""Exercise the packaged TPV API on loopback with a synthetic test merchant."""
import base64
import hashlib
import hmac
import json
import subprocess
import urllib.parse
import urllib.request
import uuid


def encoded(data):
    return base64.urlsafe_b64encode(data).rstrip(b'=').decode()


def test_checkout(fetch, path, bill, read):
    origin = 'https://demo.example.invalid'
    key = 'PruebasFilaPagosSinDinero'
    bill(action='terminal', config=dict(fuc='999008881', terminal='001',
                                       key=key, origin=origin, bizum=True))
    fetch('demo/' + path, dict(action='enrol', people=[['Ensayo TPV', False]], due=7900, award=150))
    member = read()['fees'][-1]['household']
    payment = dict(action='payment', member=member, key=str(uuid.uuid4()),
                   method='TPV', channel='redsys_bizum', cents=7900)
    response = fetch('demo/' + path, payment)
    assert response['pending'] and not response['grant']
    order = response['checkout']
    assert fetch('demo/' + path, payment)['checkout'] == order
    assert order['action'] == 'https://sis-t.redsys.es:25443/sis/realizarPago'
    fields = order['fields']
    data = fields['Ds_MerchantParameters']
    params = json.loads(base64.urlsafe_b64decode(data + '==='))
    assert params['DS_MERCHANT_PAYMETHODS'] == 'z'
    assert params['DS_MERCHANT_AMOUNT'] == '7900'
    assert params['DS_MERCHANT_ORDER'] == order['order']
    assert key not in json.dumps(read()) and key not in json.dumps(response)
    raw = subprocess.check_output(['openssl', 'enc', '-aes-128-cbc', '-e',
                                   '-iv', '0' * 32, '-K', key[:16].encode().hex()],
                                  input=order['order'].encode())
    signing_key = base64.b64encode(raw)

    def signed(text):
        return encoded(hmac.digest(signing_key, text.encode(), hashlib.sha512))

    assert hmac.compare_digest(fields['Ds_Signature'], signed(data))
    callback = urllib.parse.urlsplit(params['DS_MERCHANT_MERCHANTURL'])
    assert callback.netloc == 'demo.example.invalid'
    assert callback.path.startswith('/api/payments/redsys/')
    # Never open URLs from external input. This is the packaged local server.
    local = 'http://127.0.0.1:3275' + callback.path
    agent = urllib.request.build_opener(urllib.request.ProxyHandler({}))

    def notify(code):
        body = dict(Ds_MerchantCode='999008881', Ds_Terminal='1', Ds_Order=order['order'],
                    Ds_Amount='7900', Ds_TransactionType='0', Ds_Currency='978', Ds_Response=code)
        value = encoded(json.dumps(body).encode())
        form = dict(Ds_SignatureVersion='HMAC_SHA512_V2',
                    Ds_MerchantParameters=value, Ds_Signature=signed(value))
        with agent.open(local, data=urllib.parse.urlencode(form).encode(), timeout=6) as result:
            assert result.read() == b'OK'

    notify('9999')
    assert read()['fees'][-1]['balance'] == 0
    notify('0000')
    before = read()
    assert before['fees'][-1]['balance'] == 150
    assert before['fees'][-1]['paid'] == 7900
    notify('0000')
    assert read()['revision'] == before['revision']
    print('TPV de prueba por HTTP local. Firma independiente, espera, autorización y repetición OK.')

    # A reservation is local. Never invoke the external session creation step.
    destination = str(uuid.uuid4())
    config = dict(adapter='stripe-test', key='rk_test_EnsayoLocal0000',
                  webhook='whsec_EnsayoLocal0000', endpoint=destination, origin=origin)
    bill(action='terminal', config=config)
    current = read()['billing']['terminal']
    assert current['webhookUrl'] == origin + '/api/payments/stripe/' + destination
    fetch('demo/' + path, dict(action='enrol', people=[['Ensayo Stripe', False]], due=8300, award=150))
    charge = dict(action='payment', member=read()['fees'][-1]['household'],
                  key=str(uuid.uuid4()), method='TPV', channel='stripe_card', cents=8300)
    response = fetch('demo/' + path, charge)
    assert response['pending'] and not response['grant']
    order = response['checkout']
    assert order['channel'] == 'stripe_card' and order['cents'] == 8300
    assert fetch('demo/' + path, charge)['checkout'] == order
    after = read()
    assert after['fees'][-1]['balance'] == 0 and after['fees'][-1]['paid'] == 0
    assert 'EnsayoLocal0000' not in json.dumps(after)
    assert 'url' not in order and 'fields' not in order
    print('Stripe de pruebas. Cambio de TPV, reserva de 83 € y reintento sin llamada externa OK.')
