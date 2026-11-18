// === Imports
import type { Metadata } from "next";
import "./globals.css";

// === Metadata
export const metadata: Metadata = {
  title: "VibeCast | Multistreaming Studio",
  description: "Cloud video relay and 1-click social destination broadcast studio",
};

// === Layout Component
export default function RootLayout({
  children,
}: {
  children: React.ReactNode;
}): React.JSX.Element {
  return (
    <html lang="en">
      <body className="antialiased bg-slate-950 text-slate-100 min-h-screen">
        {children}
      </body>
    </html>
  );
}
