import type { Metadata } from "next";
import { NewCompetition } from "@/features/manage/competitions";
import { Guard } from "@/lib/auth/session";

export const metadata: Metadata = { title: "New competition" };

export default function Page() {
  return (
    <Guard need="competition.create">
      <NewCompetition />
    </Guard>
  );
}
