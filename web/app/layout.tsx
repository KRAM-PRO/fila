import "@fontsource-variable/manrope";
import "./style.css";
import "./design.css";
import "./access.css";
import "./platform.css";
import "./club.css";
import "./billing.css";
import "./points.css";
import "./operations.css";
import "./pos.css";
import "./visitors.css";
import "./kit.css";
import "./motion.css";
import "./languages.css";
import type { Metadata } from "next";
export const metadata: Metadata = {
  title: "Filà · Gestión de cábilas",
  description: "Cuotas, socios y barra de tu cábila",
  other: { "fila-origin": "KSI-FILA-76AF-1D23" },
  robots: { index: false, follow: false },
};
export default function Layout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="es">
      <body>{children}</body>
    </html>
  );
}
