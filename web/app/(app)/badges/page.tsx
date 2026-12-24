import type { Metadata } from "next";
import { BadgesPage } from "@/features/learning/badges-page";
import { Guard } from "@/lib/auth/session";

export const metadata: Metadata = { title: "Badges" };

export default function Page() {
  return (
    <Guard need="badge.view">
      <BadgesPage />
    </Guard>
  );
}
