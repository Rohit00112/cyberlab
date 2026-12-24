import type { Metadata } from "next";
import { ManageLabs } from "@/features/manage/operations";
import { Guard } from "@/lib/auth/session";

export const metadata: Metadata = { title: "All labs" };

export default function Page() {
  return (
    <Guard need="lab.admin">
      <ManageLabs />
    </Guard>
  );
}
