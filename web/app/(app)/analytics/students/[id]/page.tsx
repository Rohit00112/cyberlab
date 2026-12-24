import type { Metadata } from "next";
import { StudentPage } from "@/features/analytics/details";
import { Guard } from "@/lib/auth/session";

export const metadata: Metadata = { title: "Analytics of a person" };

export default async function Page({ params }: PageProps<"/analytics/students/[id]">) {
  return (
    <Guard need="analytics.view">
      <StudentPage id={(await params).id} />
    </Guard>
  );
}
