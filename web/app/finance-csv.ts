import { download } from "./operations";

export function csv(rows: (string | number)[][], name: string) {
  download(
    new Blob(
      [
        "\ufeff" +
          rows
            .map((r) =>
              r
                .map((v) =>
                  typeof v === "number"
                    ? String(v)
                    : '"' +
                      String(v)
                        .replace(/^(\s*[+=@-])/, "'$1")
                        .replaceAll('"', '""') +
                      '"',
                )
                .join(";"),
            )
            .join("\r\n"),
      ],
      { type: "text/csv;charset=utf-8" },
    ),
    name + ".csv",
  );
}
