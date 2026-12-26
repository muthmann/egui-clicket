/**
 * What the plans cost and contain. `undefined` means not decided yet: the page says so,
 * and `PUBLISH=1` refuses to build. The server enforces the same limits.
 */
export interface Plan {
  name: string;
  summary: string;
  /** For example `€19`. What it applies to goes in `priceNote`. */
  price?: string;
  priceNote?: string;
  place: string;
  projects?: string;
  tickets?: string;
  members?: string;
  testers: string;
  retention?: string;
  action: { label: string; to: "docs" | "signup" };
}

export const plans: Plan[] = [
  {
    name: "Local",
    summary: "The open source library, for you and your coding agent.",
    price: "€0",
    place: "On your computer",
    projects: "No limit",
    tickets: "No limit",
    members: "No accounts",
    testers: "Anyone with your code",
    retention: "Until you delete them",
    action: { label: "Read the docs", to: "docs" },
  },
  {
    name: "Free",
    summary: "To try the inbox with one app.",
    price: "€0",
    place: "In your inbox",
    projects: "1",
    tickets: "Up to 100",
    members: "Up to 3",
    testers: "No limit, no accounts",
    retention: "Open tickets stay. Closed ones go after 90 days, or a time you set",
    action: { label: "Create an inbox", to: "signup" },
  },
  {
    name: "Team",
    summary: "For teams that ship egui apps to testers or customers.",
    price: "€19",
    priceNote: "per month plus tax, cancel any month",
    place: "In your inbox",
    projects: "Up to 20",
    tickets: "Up to 5,000",
    members: "Up to 50",
    testers: "No limit, no accounts",
    retention: "Open tickets stay. Closed ones go after 90 days, or a time you set",
    action: { label: "Create an inbox", to: "signup" },
  },
];

export const undecided = plans.flatMap((plan) =>
  (["price", "projects", "tickets", "members", "retention"] as const)
    .filter((key) => !plan[key])
    .map((key) => `${plan.name}: ${key}`),
);
