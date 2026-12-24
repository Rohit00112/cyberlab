import { CalendarClock, Radio } from "lucide-react";
import { RouteLine, type Stop } from "@/components/ui/route-line";
import { Tag, type Tone } from "@/components/ui/tag";
import type { Schema } from "@/lib/api/client";
import { moment, words } from "@/lib/format";

export const STATUSES = ["draft", "registration", "scheduled", "live", "finished", "archived"];
const TONES: Record<string, Tone> = { registration: "info", scheduled: "info", live: "good" };

export function CompetitionStatus({ status }: { status: string }) {
  const icon = status === "live" ? <Radio aria-hidden /> : status === "registration" || status === "scheduled" ? <CalendarClock aria-hidden /> : null;
  return <Tag tone={TONES[status]} icon={icon}>{status === "registration" ? "Registration open" : words(status)}</Tag>;
}

export const registrationOpen = (status: string) => status === "registration" || status === "scheduled";

/** The phases every competition goes through, drawn as stops. */
export function Phases({ competition }: { competition: Schema["CompetitionSummary"] }) {
  const { status, start_at, end_at } = competition;
  const phases: [string, string, string?][] = [
    ["registration", "Registration"],
    ["scheduled", "Scheduled"],
    ["live", "Live", start_at ? moment(start_at) : undefined],
    ["finished", "Finished", end_at ? moment(end_at) : undefined],
  ];
  const at = status === "archived" ? phases.length : phases.findIndex(([name]) => name === status);
  const stops: Stop[] = phases.map(([key, label, detail], index) => ({
    key, label, detail, state: index < at ? "done" : index === at ? "current" : "ahead",
  }));
  return <RouteLine stops={stops} direction="across" label="Phases of the competition" />;
}
