import {
  Award, Bell, ChartColumn, FileText, FlaskConical, Flag, GraduationCap, HardDrive, LayoutDashboard, Megaphone, Microscope, Route,
  ScrollText, Server, Swords, Trophy, UserRound, Users, type LucideIcon,
} from "lucide-react";

export interface Destination {
  href: string;
  label: string;
  icon: LucideIcon;
  need?: string;
}

export const GROUPS: { label: string; items: Destination[] }[] = [
  {
    label: "Learn",
    items: [
      { href: "/dashboard", label: "Dashboard", icon: LayoutDashboard },
      { href: "/challenges", label: "Challenges", icon: Flag },
      { href: "/labs", label: "Labs", icon: FlaskConical, need: "lab.launch" },
      { href: "/paths", label: "Learning paths", icon: Route, need: "learning_path.view" },
    ],
  },
  {
    label: "Compete",
    items: [
      { href: "/competitions", label: "Competitions", icon: Swords },
      { href: "/leaderboard", label: "Leaderboard", icon: Trophy },
    ],
  },
  {
    label: "Progress",
    items: [
      { href: "/skills", label: "Skills", icon: GraduationCap, need: "skill.view" },
      { href: "/badges", label: "Badges", icon: Award, need: "badge.view" },
      { href: "/profile", label: "Profile", icon: UserRound },
      { href: "/announcements", label: "Announcements", icon: Bell },
    ],
  },
  {
    label: "Manage",
    items: [
      { href: "/analytics", label: "Analytics", icon: ChartColumn, need: "analytics.view" },
      { href: "/admin/challenges", label: "Edit challenges", icon: FileText, need: "challenge.edit" },
      { href: "/admin/paths", label: "Edit paths", icon: Route, need: "learning_path.manage" },
      { href: "/admin/badges", label: "Edit badges", icon: Award, need: "badge.manage" },
      { href: "/admin/competitions", label: "Run competitions", icon: Swords, need: "competition.manage" },
      { href: "/admin/announcements", label: "Announce", icon: Megaphone, need: "competition.manage" },
      { href: "/admin/labs", label: "All labs", icon: Server, need: "lab.admin" },
      { href: "/admin/templates", label: "Machine templates", icon: HardDrive, need: "challenge.edit" },
      { href: "/admin/users", label: "People", icon: Users, need: "user.view" },
      { href: "/admin/audit", label: "Audit log", icon: ScrollText, need: "audit.view" },
      { href: "/research", label: "Research", icon: Microscope, need: "analytics.research" },
    ],
  },
];
/** The bar at the bottom of a phone. */
export const MAIN = ["/dashboard", "/challenges", "/labs", "/competitions"];

export const isHere = (path: string, href: string) => path === href || path.startsWith(`${href}/`);
