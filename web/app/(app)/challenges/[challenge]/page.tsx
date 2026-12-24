import type { Metadata } from "next";
import { ChallengePage } from "@/features/challenges/challenge-page";

export const metadata: Metadata = { title: "Challenge" };

export default async function Page({ params }: PageProps<"/challenges/[challenge]">) {
  return <ChallengePage name={(await params).challenge} />;
}
