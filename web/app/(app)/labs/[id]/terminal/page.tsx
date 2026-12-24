import type { Metadata } from "next";
import { LabTerminalPage } from "@/features/labs/lab-terminal-page";

export const metadata: Metadata = { title: "Lab terminal" };

export default async function Page({ params }: { params: Promise<{ id: string }> }) {
  return <LabTerminalPage labId={(await params).id} />;
}
