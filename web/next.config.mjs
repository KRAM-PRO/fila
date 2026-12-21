const config = {
  // A signed app bundle is immutable, including on the first request.
  ...(process.env.FILA_BUNDLE === "1"
    ? { output: "standalone", experimental: { isrFlushToDisk: false } }
    : {}),
  // Logos and product images are prepared by the Rust API.
  images: { unoptimized: true },
  devIndicators: false,
  poweredByHeader: false,
  async rewrites() {
    return [
      {
        source: "/api/:path*",
        destination: "http://127.0.0.1:4275/api/:path*",
      },
    ];
  },
  async headers() {
    return [
      {
        source: "/:path*",
        headers: [
          { key: "X-Frame-Options", value: "DENY" },
          { key: "Referrer-Policy", value: "no-referrer" },
          { key: "Cache-Control", value: "no-store" },
        ],
      },
    ];
  },
};
export default config;
