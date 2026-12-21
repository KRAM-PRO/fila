import { normalize } from "./model";
export type Family = {
  reference: string;
  people: [string, boolean][];
  due: number;
  award: number;
  contact: string;
};
export const template =
  "Familia;Nombre;Menor;Cuota;Puntos;Correo\r\nF01;Carmen Soler;No;300;150;carmen@example.invalid\r\nF01;Hugo Soler;Sí;;;\r\nF02;Marta Torres;No;150;75;\r\n";
export function groupRows(rows: unknown[][]): Family[] {
  const [header, ...lines] = rows.filter((row) =>
    row.some((v) => String(v ?? "").trim()),
  );
  const clean = (v: unknown) => String(v ?? "").trim();
  if (
    !header ||
    header.map((v) => normalize(clean(v))).join(";") !==
      "familia;nombre;menor;cuota;puntos;correo"
  )
    throw Error("Usa las seis columnas de la plantilla en el mismo orden.");
  if (!lines.length || lines.length > 500)
    throw Error("La hoja debe contener entre 1 y 500 personas.");
  const groups = new Map<string, Family>();
  lines.forEach((row, i) => {
    const [reference, n, m, amount = "", points = "", contact = ""] =
      row.map(clean);
    const error = (s: string) => {
      throw Error("Fila " + (i + 2) + " · " + s);
    };
    if (
      !reference ||
      reference.length > 80 ||
      !n ||
      n.length > 70 ||
      row.length > 6
    )
      error("Revisa la referencia de familia, el nombre y las columnas.");
    const key = normalize(m || "");
    if (!["si", "no", "1", "0", "true", "false"].includes(key))
      error("Indica Sí o No en Menor.");
    const minor = ["si", "1", "true"].includes(key);
    const id = reference.toLowerCase();
    if (!groups.has(id)) {
      if (minor) error("El responsable debe ser adulto.");
      const due = Math.round(Number(amount.replace(",", ".")) * 100);
      if (
        !/^\d+([.,]\d{1,2})?$/.test(amount) ||
        due <= 0 ||
        due > 100000000 ||
        !/^\d+$/.test(points) ||
        +points > 1000000
      )
        error("Revisa el importe en euros y los puntos del responsable.");
      if (contact && !/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(contact))
        error("Correo de contacto no válido.");
      groups.set(id, { reference, due, award: +points, contact, people: [] });
    } else if (amount || points || contact)
      error(
        "Indica cuota, puntos y correo solo en la primera fila de la familia.",
      );
    const f = groups.get(id)!;
    if (f.people.length >= 12) error("Máximo 12 integrantes por cuota.");
    f.people.push([n, minor]);
  });
  return [...groups.values()];
}
export async function readFamilies(file: File) {
  if (file.size > 2 * 1024 * 1024) throw Error("El archivo supera 2 MB.");
  if (/\.xlsx$/i.test(file.name)) {
    const { readSheet } = await import("read-excel-file/browser");
    const rows = await readSheet(file, 1).catch(() => {
      throw Error("No se pudo leer la primera hoja del libro Excel.");
    });
    return groupRows(rows);
  }
  if (!/\.csv$/i.test(file.name))
    throw Error("Selecciona un archivo .xlsx o .csv.");
  const { default: parser } = await import("papaparse");
  const parsed = parser.parse<string[]>(await file.text(), {
    skipEmptyLines: "greedy",
    delimitersToGuess: [";", ",", "\t"],
  });
  if (parsed.errors.length)
    throw Error("CSV no válido. Revisa las comillas y los separadores.");
  return groupRows(parsed.data);
}
