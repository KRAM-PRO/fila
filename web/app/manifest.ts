import type { MetadataRoute } from "next";
export default function manifest(): MetadataRoute.Manifest {
  return {
    name: "Filà · Gestión de cábilas",
    short_name: "Filà",
    start_url: "/",
    display: "standalone",
    background_color: "#f6f7f5",
    theme_color: "#126653",
    icons: [{ src: "/fila.svg", sizes: "any", type: "image/svg+xml" }],
  };
}
