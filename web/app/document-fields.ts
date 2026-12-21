// Suggestions for a single page. Never convert free-form text into a stock
// quantity, an amount or a payment. Skip conflicting values for the same field.
export type DocumentFields = Partial<
  Record<"invoice" | "note" | "code" | "due_date" | "until", string>
>;
type Field = keyof DocumentFields;
const prefix =
  /^(?:(?:n[uú]m(?:ero)?|number|no)(?=[.:#\s])\.?|n\.?[º°]\.?|#)\s*/i;
const labels: [Field, RegExp][] = [
  ["invoice", /^(?:factura|invoice)\b/i],
  ["note", /^(?:albar[áaà]n?|delivery note)(?=\s|[:#]|$)/iu],
  ["code", /^(?:lote|lot|batch)\b/i],
  [
    "until",
    /^(?:fecha de caducidad|data de caducitat|caducidad|caducitat|expiry(?: date)?|expires|best before)\b/i,
  ],
  [
    "due_date",
    /^(?:fecha de vencimiento|data de venciment|vencimiento|venciment|due date)\b/i,
  ],
];
function asDate(s: string) {
  const match = s.match(/^(\d{4}|\d{1,2})[./-](\d{1,2})[./-](\d{1,2}|\d{4})$/);
  if (!match) return "";
  const [, a, m, b] = match;
  const [y, d] = a.length === 4 ? [a, b] : [b, a];
  if (y.length !== 4 || d.length > 2 || +y < 1900 || +y > 2199) return "";
  const iso = y + "-" + m.padStart(2, "0") + "-" + d.padStart(2, "0");
  const dt = new Date(iso + "T00:00:00Z");
  return Number.isFinite(dt.valueOf()) && dt.toISOString().slice(0, 10) === iso
    ? iso
    : "";
}
export function documentFields(text: string): DocumentFields {
  const result: DocumentFields = {};
  const skip = new Set<Field>();
  for (const raw of text.split(/\r?\n/)) {
    if (raw.length > 180) continue;
    const line = raw.trim().replace(prefix, "").trimStart();
    for (const [field, pattern] of labels) {
      const label = line.match(pattern);
      if (!label) continue;
      const tail = line
        .slice(label[0].length)
        .trim()
        .replace(/^[:#]\s*/, "")
        .replace(prefix, "")
        .replace(/^[:#]\s*/, "")
        .trim();
      const value =
        field === "until" || field === "due_date"
          ? asDate(tail)
          : /^[A-Za-z0-9][A-Za-z0-9./_-]{1,59}$/.test(tail) &&
              /\d/.test(tail) &&
              !asDate(tail)
            ? tail
            : "";
      if (!value || (result[field] !== undefined && result[field] !== value))
        skip.add(field);
      else result[field] = value;
      break;
    }
  }
  for (const field of skip) delete result[field];
  // A page listing more than one lot cannot tie an expiry to one of them.
  if (skip.has("code") || skip.has("note")) delete result.until;
  if (skip.has("note")) delete result.code;
  if (skip.has("invoice")) delete result.due_date;
  return result;
}
