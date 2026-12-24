import type { Metadata, Viewport } from "next";
import { Overpass, Overpass_Mono } from "next/font/google";
import { headers } from "next/headers";
import { CSPProvider } from "@base-ui/react/csp-provider";
import type { ReactNode } from "react";
import { Toasts } from "@/components/ui/toast";
import { THEME_SCRIPT } from "@/lib/theme";
import "./globals.css";

const sans = Overpass({ subsets: ["latin"], variable: "--font-overpass", display: "swap" });
const mono = Overpass_Mono({ subsets: ["latin"], variable: "--font-overpass-mono", display: "swap", preload: false });

export const metadata: Metadata = {
  title: { default: "Rangeway", template: "%s | Rangeway" },
  description: "Rangeway is an isolated cybersecurity range: hands-on challenges, private lab machines, learning paths, and live competitions.",
};
export const viewport: Viewport = {
  themeColor: [
    { media: "(prefers-color-scheme: light)", color: "#eef1f3" },
    { media: "(prefers-color-scheme: dark)", color: "#1a2027" },
  ],
};

export default async function RootLayout({ children }: { children: ReactNode }) {
  // Reading the nonce also makes every page render per request, which the policy needs.
  const nonce = (await headers()).get("x-nonce") ?? undefined;
  return (
    <html lang="en" className={`${sans.variable} ${mono.variable}`} suppressHydrationWarning>
      <head>
        <script nonce={nonce} suppressHydrationWarning dangerouslySetInnerHTML={{ __html: THEME_SCRIPT }} />
      </head>
      <body>
        <CSPProvider nonce={nonce}>
          <div className="isolate">{children}</div>
          <Toasts />
        </CSPProvider>
      </body>
    </html>
  );
}
