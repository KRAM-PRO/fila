// Opt-in agent for an operator-supplied HTTPS gateway. No delivery when unconfigured.
const {
  FILA_RELAY_KEY: key,
  FILA_RELAY_URL: endpoint,
  FILA_RELAY_TOKEN: token,
} = process.env;
if (
  !key ||
  key.length < 32 ||
  !token ||
  !endpoint ||
  new URL(endpoint).protocol !== "https:"
)
  throw Error("Falta la configuración privada del relé HTTPS.");
async function job(body) {
  const r = await fetch("http://127.0.0.1:4275/api/relay", {
    method: "POST",
    headers: {
      "X-Fila-Client": "web",
      Authorization: "Bearer " + key,
      "content-type": "application/json",
    },
    body: JSON.stringify(body),
    redirect: "error",
    signal: AbortSignal.timeout(8000),
  });
  if (!r.ok) throw Error("No se pudo consultar la cola.");
  return r.json();
}
for (let n = 0; n < 100; n++) {
  const message = await job({});
  if (!message) break;
  const response = await fetch(endpoint, {
    method: "POST",
    redirect: "error",
    signal: AbortSignal.timeout(20000),
    headers: {
      Authorization: "Bearer " + token,
      "Content-Type": "application/json",
      "Idempotency-Key": message.id,
    },
    body: JSON.stringify(message),
  }).catch(() => null);
  await job({ id: message.id, accepted: !!response?.ok });
  if (!response?.ok)
    throw Error(
      "El relé no aceptó el mensaje. Se reintentará en una ejecución posterior.",
    );
}
