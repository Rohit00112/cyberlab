import { cookies } from "next/headers";
import type { ReactNode } from "react";
import { ArrowRight, Check, Lock, Terminal } from "lucide-react";
import { Logo } from "@/components/shell/logo";
import { RangeList, RangeMap } from "@/components/shell/range-map";
import { RouteLine } from "@/components/ui/route-line";
import { REFRESH_COOKIE } from "@/lib/auth/server";
import { CATEGORIES } from "@/lib/categories";

/** Plain links: both addresses are answered by the server, and signing in leaves this website. */
function Enter({ known, children, tone = "primary" }: { known: boolean; children: ReactNode; tone?: "primary" | "secondary" }) {
  return (
    <a
      href={known ? "/dashboard" : "/auth/login"}
      className={
        tone === "primary"
          ? "inline-flex h-12 items-center gap-2 rounded-md bg-signal px-6 text-base font-bold text-on-signal transition-colors hover:bg-signal-hover"
          : "inline-flex h-11 items-center gap-2 rounded-md border border-line-strong bg-surface px-5 text-base font-bold text-ink transition-colors hover:bg-sunken"
      }
    >
      {children}
    </a>
  );
}

const HIGHLIGHTS = [
  ["10", "security disciplines"],
  ["Isolated", "per-user lab networks"],
  ["Browser shell", "built-in or full-page"],
  ["Verified", "shareable skill portfolios"],
];

const TRACK_NOTES: Record<(typeof CATEGORIES)[number]["key"], string> = {
  linux: "Filesystem investigation, permissions, processes, and shell triage.",
  networking: "Packet captures, routing, DNS, and protocol analysis.",
  web: "Injection flaws, auth bugs, headers, and API abuse.",
  crypto: "Ciphers, encoding, hashing weaknesses, and key misuse.",
  forensics: "Metadata recovery, binary strings, and artifact reconstruction.",
  osint: "Public-record pivoting, geolocation, and open-source tracing.",
  system: "Privilege escalation, SUID abuse, and SSH hardening.",
  blue: "Log triage, spoofing detection, and incident scoping.",
  secure: "Memory safety, input handling, and defensive code review.",
  cloud: "Storage exposure, IAM misconfiguration, and least privilege.",
};

const WORKFLOW = [
  ["Pick a challenge", "Filter by discipline or difficulty, or follow what matches your skill profile."],
  ["Launch an isolated lab", "Every lab runs on your own private network with strict CPU, memory, and PID limits."],
  ["Work in the browser shell", "Dock the terminal beneath the instructions or open it full-page in another tab."],
  ["Capture and submit the flag", "Valid flags score immediately, update your profile, and close that lab automatically."],
];

const ISOLATION = [
  ["Private internal networks", "Each learner gets a dedicated bridge network with no published host ports."],
  ["Hardened containers", "All Linux capabilities are dropped except a narrow allowlist, with no-new-privileges enabled."],
  ["Per-session flags", "Dynamic flags are injected before boot and verified as SHA-256 hashes only."],
  ["Automatic teardown", "Solving a challenge closes its lab right away; idle labs expire and are reaped on schedule."],
];

const CAPABILITIES = [
  ["Browser & full-page terminal", "Connect directly to running containers over a short-lived WebSocket ticket relayed through the Docker gate. Resize the bottom dock while reading hints, or expand into a dedicated tab."],
  ["Guided learning paths", "Sequence challenges so each solve unlocks the next step, giving cohorts and self-learners a clear progression across disciplines."],
  ["Timed competitions", "Run individual or team events with scheduled phases, registration cutoffs, override scoring, and live leaderboards."],
  ["Verified skill portfolios", "Share a live summary of rank, solved challenges, badges, and competency scores backed directly by platform records."],
];

function TerminalPreview() {
  return (
    <div
      aria-label="Preview of an isolated Rangeway terminal session"
      className="overflow-hidden rounded-lg border border-line bg-[#141a20] text-[#eef2f5]"
    >
      <div className="flex items-center justify-between gap-3 border-b border-[#2b353f] bg-[#1b232b] px-4 py-2.5 text-sm">
        <div className="flex min-w-0 items-center gap-2">
          <Terminal aria-hidden className="size-4 shrink-0 text-[#a9b5c0]" />
          <span className="font-bold text-[#eef2f5]">Terminal</span>
          <span className="truncate text-[#a9b5c0]">Basic Linux Investigation</span>
        </div>
        <span className="inline-flex shrink-0 items-center gap-1.5 rounded-sm bg-[#1f3d2b] px-2 py-0.5 text-xs font-bold text-[#7fd39a]">
          <Check aria-hidden className="size-3.5" />
          Connected
        </span>
      </div>
      <div className="overflow-x-auto px-4 py-5 font-mono text-sm leading-7 sm:px-5">
        <p><span className="text-[#ffcb3a]">$</span> id</p>
        <p className="text-[#a9b5c0]">uid=1000(learner) gid=1000(learner) groups=1000(learner)</p>
        <p className="mt-2"><span className="text-[#ffcb3a]">$</span> find /opt -name &quot;flag.txt&quot; 2&gt;/dev/null</p>
        <p className="text-[#a9b5c0]">/opt/challenge/flag.txt</p>
        <p className="mt-2"><span className="text-[#ffcb3a]">$</span> cat /opt/challenge/flag.txt</p>
        <p className="font-bold text-[#7fd39a]">RW&#123;lab-83f424ed48ef6672&#125;</p>
      </div>
      <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-1 border-t border-[#2b353f] bg-[#1a2027] px-4 py-2.5 text-xs text-[#a9b5c0]">
        <span className="inline-flex items-center gap-1.5">
          <Lock aria-hidden className="size-3.5 shrink-0" />
          Internal network · Caps dropped
        </span>
        <span>Closes automatically on solve</span>
      </div>
    </div>
  );
}

export default async function Landing() {
  const known = (await cookies()).has(REFRESH_COOKIE);
  return (
    <div className="min-h-dvh bg-ground text-ink">
      <header className="sticky top-0 z-30 border-b border-line bg-surface">
        <div className="mx-auto flex h-16 max-w-6xl items-center justify-between gap-4 px-4 sm:px-6">
          <Logo />
          <nav aria-label="Landing sections" className="hidden items-center gap-6 text-sm font-bold text-muted md:flex">
            <a href="#tracks" className="transition-colors hover:text-ink">Disciplines</a>
            <a href="#workflow" className="transition-colors hover:text-ink">How it works</a>
            <a href="#capabilities" className="transition-colors hover:text-ink">Platform</a>
          </nav>
          <a
            href={known ? "/dashboard" : "/auth/login"}
            className="inline-flex h-9 items-center rounded-md px-3 text-sm font-bold transition-colors hover:bg-sunken"
          >
            {known ? "Dashboard" : "Sign in"}
          </a>
        </div>
      </header>

      <main>
        <section className="mx-auto max-w-6xl px-4 pt-12 pb-16 sm:px-6 sm:pt-16 lg:pt-20 lg:pb-20">
          <div className="grid items-center gap-12 lg:grid-cols-[minmax(0,1fr)_minmax(0,1.02fr)] lg:gap-14">
            <div className="min-w-0">
              <h1 className="text-3xl tracking-[-0.025em] sm:text-4xl">
                <span className="block">Train on live systems.</span>
                Prove real readiness.
              </h1>
              <p className="mt-5 max-w-[46ch] text-lg text-muted">
                Rangeway is a hands-on cybersecurity range with isolated per-user labs, an in-browser terminal, guided paths, and timed competitions across ten disciplines.
              </p>
              <div className="mt-8 flex flex-wrap items-center gap-x-5 gap-y-3">
                <Enter known={known}>
                  {known ? "Go to dashboard" : "Enter the range"}
                  <ArrowRight aria-hidden className="size-4" />
                </Enter>
                <a href="#tracks" className="link text-sm font-bold">
                  Explore the ten tracks
                </a>
              </div>
              <dl className="mt-10 grid grid-cols-2 gap-x-6 gap-y-4 border-t border-line pt-6 sm:grid-cols-4">
                {HIGHLIGHTS.map(([value, label]) => (
                  <div key={value}>
                    <dt className="text-xs text-muted">{label}</dt>
                    <dd className="nums text-base font-extrabold text-ink">{value}</dd>
                  </div>
                ))}
              </dl>
            </div>
            <div className="min-w-0">
              <TerminalPreview />
            </div>
          </div>
        </section>

        <section id="tracks" className="border-y border-line bg-surface">
          <div className="mx-auto max-w-6xl px-4 py-16 sm:px-6 sm:py-20">
            <div className="max-w-2xl">
              <h2 className="text-2xl tracking-[-0.02em]">Ten disciplines, one isolated range</h2>
              <p className="mt-3 text-muted">
                Every challenge belongs to a distinct track with its own code, skill scoring, and progression route.
              </p>
            </div>
            <div className="mt-8 hidden lg:block">
              <RangeMap />
            </div>
            <div className="mt-8 lg:hidden">
              <RangeList />
            </div>
            <dl className="mt-10 grid gap-x-10 border-t border-line sm:grid-cols-2">
              {CATEGORIES.map(({ key, code, name }) => (
                <div key={key} className="flex items-start gap-3.5 border-b border-line py-4">
                  <span
                    aria-hidden
                    className="mt-0.5 grid h-7 w-9 shrink-0 place-items-center rounded-sm text-xs font-extrabold text-[var(--on-route)]"
                    style={{ background: `var(--route-${key})` }}
                  >
                    {code}
                  </span>
                  <div className="min-w-0">
                    <dt className="font-bold text-ink">{name}</dt>
                    <dd className="text-sm text-muted">{TRACK_NOTES[key]}</dd>
                  </div>
                </div>
              ))}
            </dl>
          </div>
        </section>

        <section id="workflow" className="mx-auto max-w-6xl px-4 py-16 sm:px-6 sm:py-20">
          <div className="grid gap-14 lg:grid-cols-[minmax(0,1.08fr)_minmax(0,0.92fr)] lg:gap-16">
            <div>
              <h2 className="mb-8 text-2xl tracking-[-0.02em]">From catalogue to captured flag</h2>
              <RouteLine
                label="How a Rangeway challenge works"
                stops={WORKFLOW.map(([label, detail], index) => ({
                  key: label,
                  label,
                  detail,
                  state: index === WORKFLOW.length - 1 ? ("current" as const) : ("ahead" as const),
                }))}
              />
            </div>
            <div>
              <h2 className="mb-6 text-2xl tracking-[-0.02em]">Isolated by default</h2>
              <dl className="divide-y divide-line border-y border-line">
                {ISOLATION.map(([title, body]) => (
                  <div key={title} className="py-4">
                    <dt className="font-bold text-ink">{title}</dt>
                    <dd className="mt-1 text-sm text-muted">{body}</dd>
                  </div>
                ))}
              </dl>
            </div>
          </div>
        </section>

        <section id="capabilities" className="border-y border-line bg-surface">
          <div className="mx-auto grid max-w-6xl gap-10 px-4 py-16 sm:px-6 sm:py-20 lg:grid-cols-[19rem_minmax(0,1fr)] lg:gap-16">
            <div>
              <h2 className="text-2xl tracking-[-0.02em] lg:sticky lg:top-24">
                Built for solo practice, cohorts, and live competitions
              </h2>
            </div>
            <dl className="divide-y divide-line border-y border-line">
              {CAPABILITIES.map(([title, body]) => (
                <div key={title} className="py-5">
                  <dt className="text-lg font-extrabold text-ink">{title}</dt>
                  <dd className="mt-1.5 max-w-prose text-muted">{body}</dd>
                </div>
              ))}
            </dl>
          </div>
        </section>

        <section className="mx-auto max-w-6xl px-4 py-14 sm:px-6 sm:py-16">
          <div className="flex flex-wrap items-center justify-between gap-6 border-b border-line pb-10">
            <div>
              <h2 className="text-2xl tracking-[-0.02em]">Ready to enter the range?</h2>
              <p className="mt-2 max-w-lg text-muted">
                Sign in with your account to launch an isolated lab, continue a learning path, or join a live event.
              </p>
            </div>
            <Enter known={known} tone="secondary">
              {known ? "Open dashboard" : "Sign in"}
              <ArrowRight aria-hidden className="size-4" />
            </Enter>
          </div>
        </section>
      </main>

      <footer className="mx-auto flex max-w-6xl flex-wrap items-center justify-between gap-4 px-4 pb-10 text-sm text-muted sm:px-6">
        <Logo />
        <p>Use what you learn here only on systems you own or are authorized to test.</p>
      </footer>
    </div>
  );
}
