import {
  Award, Bug, Cpu, FlaskConical, Flag, Globe, KeyRound, Medal, Radio, Search, Shield, Swords, Terminal, Trophy, type LucideIcon,
} from "lucide-react";
import { cn } from "@/lib/cn";

const ICONS: Record<string, LucideIcon> = {
  first_solve: Flag, solver_5: Medal, solver_10: Medal, solver_25: Trophy, web_champ: Globe, crypto_champ: KeyRound,
  forensics_champ: Search, linux_champ: Terminal, network_champ: Radio, blue_team_champ: Shield, lab_pioneer: FlaskConical,
  ctf_veteran: Swords, ctf_winner: Trophy,
};
/** The icon that a teacher stored with the badge, drawn in the style of the website. */
const STORED: Record<string, LucideIcon> = {
  "🚩": Flag, "🥉": Medal, "🥈": Medal, "🥇": Trophy, "🏆": Trophy, "🌐": Globe, "🔐": KeyRound, "🔑": KeyRound, "🔍": Search,
  "🐧": Terminal, "📡": Radio, "🛡️": Shield, "🧪": FlaskConical, "⚔️": Swords, "🐛": Bug, "⚙️": Cpu,
};

export function BadgeIcon({ badge, locked, className }: { badge: { code: string; icon?: string | null }; locked?: boolean; className?: string }) {
  const Icon = ICONS[badge.code] ?? STORED[badge.icon?.trim() ?? ""] ?? Award;
  return (
    <span
      aria-hidden
      className={cn("grid size-11 shrink-0 place-items-center rounded-full border-4", locked ? "border-line-strong text-muted" : "border-ink bg-signal text-on-signal dark:border-on-signal", className)}
    >
      <Icon className="size-5" />
    </span>
  );
}

const plural = (value: number, one: string) => (value === 1 ? `one ${one}` : `${value} ${one}s`);

/** The rule of a badge in words. The rules are in crates/domain/src/badges.rs. */
export function requirement(badge: { code: string; criteria: Record<string, unknown> }): string {
  const rule = String(badge.criteria.code ?? badge.code);
  const value = Math.max(1, Number(badge.criteria.value ?? 1));
  switch (rule) {
    case "first_solve": return "Solve your first challenge.";
    case "solver_n": return `Solve ${plural(value, "challenge")}.`;
    case "category_champion": return `Solve ${plural(value, `${String(badge.criteria.category ?? "")} challenge`)}.`;
    case "skill_score": return `Reach a score of ${value} in a skill.`;
    case "lab_session": return "Start a lab.";
    case "ctf_participant": return "Take part in a competition.";
    case "ctf_winner": return `Finish a competition in the top ${value}.`;
    default: return "Given by a teacher.";
  }
}
