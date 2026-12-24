"use client";
import { useEffect } from "react";
import { Failure } from "@/components/ui/states";

export default function PageError({ error, retry }: { error: Error; retry: () => void }) {
  useEffect(() => console.error(error), [error]);
  return <Failure error={new Error("This page stopped working. Try again, or go back to the dashboard.")} retry={retry} />;
}
