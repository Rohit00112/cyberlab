import type { Metadata } from "next";
import { PathsPage } from "@/features/learning/paths";
import { Guard } from "@/lib/auth/session";

export const metadata: Metadata = { title: "Learning paths" };

export default function Page() {
  return (
    <Guard need="learning_path.view">
      <PathsPage />
    </Guard>
  );
}
