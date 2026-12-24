import type { Metadata } from "next";
import { PathPage } from "@/features/learning/paths";
import { Guard } from "@/lib/auth/session";

export const metadata: Metadata = { title: "Learning path" };

export default async function Page({ params }: PageProps<"/paths/[id]">) {
  return (
    <Guard need="learning_path.view">
      <PathPage id={(await params).id} />
    </Guard>
  );
}
