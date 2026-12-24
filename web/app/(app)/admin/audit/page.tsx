import type { Metadata } from "next";
import { AuditLog } from "@/features/manage/operations";
import { Guard } from "@/lib/auth/session";

export const metadata: Metadata = { title: "Audit log" };

export default function Page() {
  return (
    <Guard need="audit.view">
      <AuditLog />
    </Guard>
  );
}
