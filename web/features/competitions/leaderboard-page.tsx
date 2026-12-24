"use client";
import Link from "next/link";
import { LinkButton } from "@/components/ui/button";
import { PageHeader } from "@/components/ui/page";
import { Empty, Load } from "@/components/ui/states";
import { Cell, Head, Table } from "@/components/ui/table";
import { useApi } from "@/lib/api/hooks";
import { usePerson } from "@/lib/auth/session";
import { cn } from "@/lib/cn";
import { number } from "@/lib/format";

/** Marks the row of the person who is looking: the current position, so it is signal yellow. */
export const You = () => <span className="ml-2 rounded-sm bg-signal px-1.5 py-0.5 text-xs font-bold text-on-signal">You</span>;

export function LeaderboardPage() {
  const list = useApi("/api/v1/leaderboard", { query: { limit: 100 } });
  const { id } = usePerson();
  return (
    <>
      <PageHeader title="Leaderboard">All points earned on challenges, with the first 100 people.</PageHeader>
      <Load from={list} empty={<Empty title="Nobody has points yet" action={<LinkButton variant="primary" href="/challenges">Choose a challenge</LinkButton>}>The first solved challenge starts the list.</Empty>}>
        {(entries) => (
          <Table label="Leaderboard" className="text-base">
            <Head columns={[{ label: "Rank", right: true }, "Name", { label: "Solved", right: true }, { label: "Points", right: true }]} />
            <tbody>
              {entries.map(({ user_id, rank, display_name, solved_count, points }) => (
                <tr key={user_id} aria-current={user_id === id || undefined} className={cn(user_id === id && "font-bold")}>
                  <Cell right className={cn("w-20", rank <= 3 && "text-xl font-extrabold")}>{rank}</Cell>
                  <Cell><Link href={`/portfolio/${user_id}`} className="link">{display_name ?? "No name"}</Link>{user_id === id ? <You /> : null}</Cell>
                  <Cell right>{number(solved_count)}</Cell>
                  <Cell right className="font-bold">{number(points)}</Cell>
                </tr>
              ))}
            </tbody>
          </Table>
        )}
      </Load>
    </>
  );
}
