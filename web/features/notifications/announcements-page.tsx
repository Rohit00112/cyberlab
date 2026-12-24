"use client";
import { LinkButton } from "@/components/ui/button";
import { PageHeader } from "@/components/ui/page";
import { Empty, Load } from "@/components/ui/states";
import { Tag } from "@/components/ui/tag";
import type { Schema } from "@/lib/api/client";
import { useApi } from "@/lib/api/hooks";
import { useCan } from "@/lib/auth/session";
import { moment, words } from "@/lib/format";

export function AnnouncementList({ items }: { items: Schema["AnnouncementOut"][] }) {
  return (
    <ol className="grid max-w-3xl">
      {items.map((item) => (
        <li key={item.id} className="border-t border-line py-5 first:border-t-0 first:pt-0">
          <article>
            <h2>{item.title}</h2>
            <div className="mt-1 flex items-center gap-3 text-sm text-muted">
              <time dateTime={item.created_at}>{moment(item.created_at)}</time>
              {item.target === "all" ? null : <Tag>About {words(item.target.replace(/^competition:/, ""))}</Tag>}
            </div>
            <p className="mt-2 max-w-prose break-words whitespace-pre-line">{item.body}</p>
          </article>
        </li>
      ))}
    </ol>
  );
}

export function AnnouncementsPage() {
  const list = useApi("/api/v1/announcements", { query: { limit: 50 } });
  const can = useCan();
  return (
    <>
      <PageHeader title="Announcements" actions={can("competition.manage") ? <LinkButton href="/admin/announcements">Write an announcement</LinkButton> : null} />
      <Load from={list} empty={<Empty title="No announcements">News about the range and competitions appears here.</Empty>}>{(items) => <AnnouncementList items={items} />}</Load>
    </>
  );
}
