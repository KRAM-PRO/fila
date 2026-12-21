import { apple } from "./passes.mjs";
import { base } from "./pass-request.mjs";
export async function signedAppleResponse(card, settings) {
  const icons = await Promise.all(
    card.icons.map(async (path) => {
      if (card.voided) return Buffer.from(path, "base64");
      if (!path.startsWith("/api/demo/")) throw Error("icon");
      const result = await fetch(base + path, {
        cache: "no-store",
        redirect: "error",
      });
      if (!result.ok) throw Error("icon");
      return Buffer.from(await result.arrayBuffer());
    }),
  );
  const body = await apple(card, icons, settings);
  return new Response(body, {
    headers: {
      ...(card.modified
        ? { "last-modified": new Date(card.modified * 1000).toUTCString() }
        : {}),
      "content-type": "application/vnd.apple.pkpass",
      "content-disposition": "attachment; filename=Fila.pkpass",
      "cache-control": "private, no-store",
    },
  });
}
