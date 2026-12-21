import "@fontsource-variable/manrope";
import "./style.css";
import "./design.css";
import type { Metadata } from "next";
export const metadata: Metadata = {
  title: "Filà · Gestión de cábilas",
  description: "Cuotas, socios y barra de tu cábila",
  robots: { index: false, follow: false },
};
export default function Layout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="es">
      <body>{children}</body>
    </html>
  );
}
