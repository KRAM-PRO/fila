export type KeyStart = {
  ticket: string;
  options: { publicKey: unknown };
  factor?: boolean;
};
export type KeyClient = {
  parseRequestOptionsFromJSON?: (
    o: unknown,
  ) => PublicKeyCredentialRequestOptions;
  parseCreationOptionsFromJSON?: (
    o: unknown,
  ) => PublicKeyCredentialCreationOptions;
};
export const keySupport = () =>
  typeof PublicKeyCredential !== "undefined" &&
  (location.hostname === "localhost" || location.protocol === "https:") &&
  !!(PublicKeyCredential as KeyClient).parseRequestOptionsFromJSON;
export async function readKey(key: KeyStart) {
  if (!keySupport())
    throw Error(
      "Las llaves de acceso requieren un navegador compatible y el dominio HTTPS configurado o localhost.",
    );
  const c = await navigator.credentials.get({
    publicKey: (PublicKeyCredential as KeyClient).parseRequestOptionsFromJSON!(
      key.options.publicKey,
    ),
  });
  if (!c) throw Error("Se ha cancelado la lectura de la llave.");
  return c;
}
