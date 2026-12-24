import type { Metadata } from "next";
import { Catalogue } from "@/features/challenges/catalogue";

export const metadata: Metadata = { title: "Challenges" };

export default function Page() {
  return <Catalogue />;
}
