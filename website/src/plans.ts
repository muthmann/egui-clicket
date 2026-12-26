/**
 * What the plans cost and contain. `undefined` means not decided yet: the page says so,
 * and `PUBLISH=1` refuses to build. The server enforces the same limits.
 */
export interface Plan {
  name: string;
  summary: string;
  /** For example `€0` or `€19 per month`. */
  price?: string;
  place: string;
  projects?: string;
  members?: string;
  testers: string;
  retention?: string;
  action: { label: string; to: "docs" | "signup" };
}

export const plans: Plan[] = [
  {
    name: "Local",
    summary: "The open source library, for you and your coding agent.",
    price: "Free",
    place: "On your computer",
    projects: "No limit",
    members: "No accounts",
    testers: "Anyone with your code",
    retention: "Until you delete them",
    action: { label: "Read the docs", to: "docs" },
  },
  {
    name: "Hosted",
    summary: "To try the inbox with one app.",
    place: "In your inbox",
    testers: "No limit, no accounts",
    action: { label: "Create an inbox", to: "signup" },
  },
  {
    name: "Team",
    summary: "For teams that ship egui apps to testers or customers.",
    place: "In your inbox",
    testers: "No limit, no accounts",
    action: { label: "Create an inbox", to: "signup" },
  },
];

export const undecided = plans.flatMap((plan) =>
  (["price", "projects", "members", "retention"] as const)
    .filter((key) => !plan[key])
    .map((key) => `${plan.name}: ${key}`),
);
