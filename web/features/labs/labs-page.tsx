"use client";
import { LinkButton } from "@/components/ui/button";
import { PageHeader, Section } from "@/components/ui/page";
import { Empty, Load } from "@/components/ui/states";
import { LabView } from "@/features/labs/lab-view";
import { isActive, useLabs, type Lab } from "@/features/labs/use-labs";
import { VpnAccess } from "@/features/labs/vpn";
import type { Schema } from "@/lib/api/client";
import { useApi } from "@/lib/api/hooks";
import { moment } from "@/lib/format";

function LabList({ labs, solved }: { labs: Lab[]; solved?: Record<string, Schema["ChallengeSubmissionStatus"]> }) {
  return (
    <ul className="panel divide-y divide-line">
      {labs.map((lab) => (
        <li key={lab.id} className="grid gap-4 px-4 py-5 sm:px-5 md:grid-cols-[15rem_1fr] md:gap-6">
          <div>
            <h3>{lab.challenge_title ?? "Challenge"}</h3>
            <p className="mt-1 text-sm text-muted">Started {moment(lab.created_at)}</p>
            {lab.network_name ? <p className="font-mono text-sm break-all text-muted">{lab.network_name}</p> : null}
          </div>
          <LabView lab={lab} closed={Boolean(solved?.[lab.challenge_id]?.solved)} extra={<LinkButton size="sm" variant="quiet" href={`/challenges/${lab.challenge_id}`}>Open the challenge</LinkButton>} />
        </li>
      ))}
    </ul>
  );
}

export function LabsPage() {
  const labs = useLabs();
  const progress = useApi("/api/v1/submissions/status");
  return (
    <>
      <PageHeader title="Labs">Each lab is a machine that only you use. It stops by itself when its time is over.</PageHeader>
      <div className="grid gap-10 xl:grid-cols-[minmax(0,1fr)_19rem]">
        <div>
          <Load from={labs} empty={
            <Empty title="You have no labs" action={<LinkButton variant="primary" href="/challenges?environment=lab">Find a challenge with a lab</LinkButton>}>
              Start one from the page of a challenge.
            </Empty>
          }>
            {(all) => {
              const [active, past] = [all.filter(isActive), all.filter((lab) => !isActive(lab))];
              return (
                <>
                  {active.length > 0 ? <Section title="Active"><LabList labs={active} solved={progress.data} /></Section> : null}
                  {past.length > 0 ? <Section title="Earlier"><LabList labs={past} solved={progress.data} /></Section> : null}
                </>
              );
            }}
          </Load>
        </div>
        <VpnAccess />
      </div>
    </>
  );
}
