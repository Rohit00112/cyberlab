import type { Metadata } from "next";
import { EditChallenge } from "@/features/manage/challenges";
import { Guard } from "@/lib/auth/session";

export const metadata: Metadata = { title: "Edit a challenge" };

export default async function Page({ params }: PageProps<"/admin/challenges/[id]/edit">) {
  return (
    <Guard need="challenge.edit">
      <EditChallenge id={(await params).id} />
    </Guard>
  );
}
