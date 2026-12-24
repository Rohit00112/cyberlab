import type { Metadata } from "next";
import { LeaderboardPage } from "@/features/competitions/leaderboard-page";

export const metadata: Metadata = { title: "Leaderboard" };

export default function Page() {
  return <LeaderboardPage />;
}
