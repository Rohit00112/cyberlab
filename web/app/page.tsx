import { cookies } from "next/headers";
import type { ReactNode } from "react";
import { Logo } from "@/components/shell/logo";
import { RangeList, RangeMap } from "@/components/shell/range-map";
import { RouteLine } from "@/components/ui/route-line";
import { REFRESH_COOKIE } from "@/lib/auth/server";

/** Plain links: both addresses are answered by the server, and signing in leaves this website. */
function Enter({ known, children }: { known: boolean; children: ReactNode }) {
  return (
    <a href={known ? "/dashboard" : "/auth/login"} className="inline-flex h-12 items-center rounded-md bg-signal px-6 text-lg font-bold text-on-signal transition-colors hover:bg-signal-hover">
      {children}
    </a>
  );
}

const STEPS = [
  ["Choose a challenge", "By field, by level, or the one suggested from your skills."],
  ["Start your lab", "If the challenge has one, you get a machine that nobody else uses. It stops by itself."],
  ["Find the flag", "Look around, break in, take notes. Stuck? Open a hint."],
  ["Submit it", "The points are yours, and your skill scores grow."],
];
const MORE = [
  ["Learning paths", "Challenges in an order that builds up. Each solved one opens the next."],
  ["Competitions", "Timed events with a live scoreboard, alone or in a team."],
  ["Your portfolio", "One link that shows your skills, badges and solved challenges to an employer or a teacher."],
];

export default async function Landing() {
  const known = (await cookies()).has(REFRESH_COOKIE);
  return (
    <>
      <header className="mx-auto flex h-16 max-w-6xl items-center justify-between px-4 sm:px-6">
        <Logo />
        <a href={known ? "/dashboard" : "/auth/login"} className="rounded-md px-3 py-2 font-bold hover:bg-sunken">{known ? "Dashboard" : "Sign in"}</a>
      </header>
      <main>
        <section className="relative mx-auto max-w-6xl lg:px-6">
          <div className="px-4 pt-8 sm:px-6 lg:absolute lg:top-0 lg:z-10 lg:max-w-[31rem] lg:px-0 lg:pt-10">
            <h1 className="text-3xl xl:text-4xl"><span className="block">Break into machines.</span> With permission.</h1>
            <p className="mt-4 max-w-md text-lg">IIC CyberLab is the cybersecurity range of IIC. Practise in ten fields, on machines made to be attacked.</p>
            <div className="mt-6"><Enter known={known}>{known ? "Go to your dashboard" : "Sign in to start"}</Enter></div>
          </div>
          <div className="hidden lg:block"><RangeMap /></div>
          <div className="mt-10 lg:hidden"><RangeList /></div>
        </section>
        <section className="mt-16 border-t border-line bg-surface">
          <div className="mx-auto grid max-w-6xl gap-12 px-4 py-16 sm:px-6 lg:grid-cols-[1fr_1fr]">
            <div>
              <h2 className="mb-8 text-2xl">From the catalogue to the flag</h2>
              <RouteLine label="How a challenge works" stops={STEPS.map(([label, detail], index) => ({ key: label, label, detail, state: index === STEPS.length - 1 ? ("current" as const) : ("ahead" as const) }))} />
            </div>
            <dl className="grid content-start gap-7">
              {MORE.map(([title, text]) => (
                <div key={title} className="border-t-4 border-ink pt-3"><dt className="text-xl font-extrabold">{title}</dt><dd className="mt-1 max-w-prose text-muted">{text}</dd></div>
              ))}
            </dl>
          </div>
        </section>
      </main>
      <footer className="mx-auto max-w-6xl px-4 py-8 text-sm text-muted sm:px-6">Use what you learn here only on systems that you own or may test.</footer>
    </>
  );
}
