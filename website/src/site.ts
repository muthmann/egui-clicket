/** Everything that changes when the product gets another name, address or owner. */
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { parse } from "smol-toml";

/** Astro always runs in website/. */
export const repositoryDir = resolve(process.cwd(), "..");

interface CargoToml {
  package: { name: string; version: string; repository: string };
  dependencies: Record<string, string | { version: string }>;
}

const cargo = parse(
  readFileSync(resolve(repositoryDir, "Cargo.toml"), "utf8"),
) as unknown as CargoToml;
const egui = cargo.dependencies.egui;

export const site = {
  name: "Clicket",
  tagline: "Click it. Ticket.",
  description:
    "Point at anything in your running egui app and say what is wrong. Clicket writes a ticket with the widget, a screenshot and the line of code that drew it.",
  repository: cargo.package.repository,
  crate: cargo.package.name,
  version: cargo.package.version,
  egui: typeof egui === "string" ? egui : egui.version,
};

const app = (process.env.APP_URL ?? "https://app.example.org").replace(/\/+$/, "");
/** The inbox runs on an address of its own, which also handles accounts. */
export const appUrls = { login: `${app}/login`, signup: `${app}/signup` };

/** What every team gets for free. The server enforces the same limits. */
export const quota = { projects: 1, tickets: 100, people: 3 };

/** From when on the terms apply. Set it once somebody has checked them, until then they are a draft. */
export const termsDate = process.env.TERMS_DATE;

/**
 * Who runs the website, for the legal pages. Read from the environment, so that a
 * private address does not end up in the history of a public repository.
 */
export const operator = {
  name: process.env.OPERATOR_NAME,
  /** Lines separated by `|`. */
  address: process.env.OPERATOR_ADDRESS?.split("|").map((line) => line.trim()),
  email: process.env.OPERATOR_EMAIL,
  /** Company that serves the website, with its address. */
  host: process.env.WEBSITE_HOST,
  /** Companies that run the inbox: server, database, e-mail. */
  inboxHosts: process.env.INBOX_HOSTS,
};

export const crateUrl = `https://crates.io/crates/${site.crate}`;
export const apiDocsUrl = `https://docs.rs/${site.crate}`;
