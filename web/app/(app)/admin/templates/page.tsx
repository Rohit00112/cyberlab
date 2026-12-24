import type { Metadata } from "next";
import { ManageTemplates } from "@/features/manage/content";
import { Guard } from "@/lib/auth/session";

export const metadata: Metadata = { title: "Machine templates" };

export default function Page() {
  return (
    <Guard need="challenge.edit">
      <ManageTemplates />
    </Guard>
  );
}
