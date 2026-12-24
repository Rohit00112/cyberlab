import type { Metadata } from "next";
import { SkillsPage } from "@/features/learning/skills-page";
import { Guard } from "@/lib/auth/session";

export const metadata: Metadata = { title: "Skills" };

export default function Page() {
  return (
    <Guard need="skill.view">
      <SkillsPage />
    </Guard>
  );
}
