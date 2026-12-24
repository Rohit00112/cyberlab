import type { Metadata } from "next";
import { ManagePaths } from "@/features/manage/content";
import { Guard } from "@/lib/auth/session";

export const metadata: Metadata = { title: "Edit paths" };

export default function Page() {
  return (
    <Guard need="learning_path.manage">
      <ManagePaths />
    </Guard>
  );
}
