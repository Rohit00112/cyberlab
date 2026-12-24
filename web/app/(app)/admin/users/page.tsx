import type { Metadata } from "next";
import { ManagePeople } from "@/features/manage/operations";
import { Guard } from "@/lib/auth/session";

export const metadata: Metadata = { title: "People" };

export default function Page() {
  return (
    <Guard need="user.view">
      <ManagePeople />
    </Guard>
  );
}
