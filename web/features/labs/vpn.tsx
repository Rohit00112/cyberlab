"use client";
import { useState } from "react";
import { Download } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Confirm } from "@/components/ui/dialog";
import { Details, Section } from "@/components/ui/page";
import { Load, Skeleton } from "@/components/ui/states";
import { API_ORIGIN, ApiError, api, describe, ok } from "@/lib/api/client";
import { useAction, useApi } from "@/lib/api/hooks";
import { authorizedFetch } from "@/lib/auth/token";
import { moment } from "@/lib/format";

/** Saves an answer of the API as a file. A plain link cannot send the access token. */
export async function download(path: string, name: string) {
  const response = await authorizedFetch(new Request(`${API_ORIGIN}/api/v1${path}`));
  if (!response.ok) throw new ApiError(response.status, describe(response.status, await response.json().catch(() => null)));
  const url = URL.createObjectURL(await response.blob());
  const given = /filename="?([^";]+)/.exec(response.headers.get("content-disposition") ?? "")?.[1];
  Object.assign(document.createElement("a"), { href: url, download: given ?? name }).click();
  setTimeout(() => URL.revokeObjectURL(url), 10_000);
}

export function VpnAccess() {
  const peer = useApi("/api/v1/vpn/peer");
  const { busy, run } = useAction();
  const [asking, setAsking] = useState(false);
  const create = () => run(() => download("/vpn/download", "cyberlab-wg.conf"), { done: "VPN file saved. Import it into WireGuard.", refresh: ["/vpn"] });
  const revoke = async () => {
    await run(() => ok(api.DELETE("/api/v1/vpn/peer")), { done: "VPN access removed", refresh: ["/vpn"] });
    setAsking(false);
  };
  return (
    <Section title="VPN access" note="You need it to reach lab machines from your own computer." className="mt-0">
      <Load from={peer} skeleton={<Skeleton className="h-28" />}>
        {(active) => active ? (
          <div className="grid gap-4">
            <Details items={[["Address", <span key="ip" className="font-mono">{active.allocated_ip}</span>], ["Created", moment(active.created_at)], ["Valid until", moment(active.expires_at)]]} />
            <p className="text-sm text-muted">The file with your private key was saved once and cannot be shown again. Lost it? Remove this access and create a new one.</p>
            <Button size="sm" className="w-fit" onClick={() => setAsking(true)}>Remove access</Button>
          </div>
        ) : (
          <div className="grid gap-3">
            <p className="text-sm text-muted">Install WireGuard, then create your file. It holds your private key, so do not share it. You can save it only once.</p>
            <Button className="w-fit" busy={busy} onClick={() => void create()}><Download aria-hidden />Create VPN file</Button>
          </div>
        )}
      </Load>
      <Confirm open={asking} onOpenChange={setAsking} title="Remove your VPN access?" action="Remove access" busy={busy} onConfirm={() => void revoke()}>
        Your present VPN file stops working. You can create a new one afterwards.
      </Confirm>
    </Section>
  );
}
