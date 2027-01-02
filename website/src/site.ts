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
  url: "https://clicket.dev",
  repository: cargo.package.repository,
  crate: cargo.package.name,
  version: cargo.package.version,
  egui: typeof egui === "string" ? egui : egui.version,
};

const app = "https://app.clicket.dev";
/** The inbox runs on an address of its own, which also handles accounts. */
export const appUrls = { login: `${app}/login`, signup: `${app}/signup` };

/**
 * What every team gets for free. The server enforces the same limits. Tickets and megabytes
 * count for all projects together.
 */
export const quota = { projects: 3, tickets: 200, megabytes: 15, people: 5 };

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
  /** Optional. German law wants a second way to reach whoever offers a commercial service. */
  phone: process.env.OPERATOR_PHONE,
};

interface Host {
  name: string;
  en: string;
  de: string;
}

/** Company that serves the website, see `wrangler.jsonc`. */
export const websiteHost = "Cloudflare, Inc., 101 Townsend Street, San Francisco, CA 94107, USA";

/** How long something that was deleted stays in the backups, see "Back up" in the server's README. */
export const backupDays = 30;

/** Companies that run the inbox. */
export const inboxHosts: Host[] = [
  {
    name: "Heroku (Salesforce, Inc., 415 Mission Street, San Francisco, CA 94105, USA)",
    en: "runs the server and the database in the European Union. It processes your IP address when you open the inbox or your app sends a ticket, to answer and to keep the service secure (Art. 6(1)(f) GDPR). It keeps logs with IP addresses for up to a week, and deletes a database within 30 days after we close it.",
    de: "betreibt Server und Datenbank in der Europäischen Union und verarbeitet deine IP-Adresse, wenn du den Posteingang öffnest oder deine App ein Ticket schickt, um zu antworten und den Dienst sicher zu betreiben (Art. 6 Abs. 1 lit. f DSGVO). Protokolle mit IP-Adressen bleiben dort höchstens eine Woche, eine Datenbank wird innerhalb von 30 Tagen gelöscht, nachdem wir sie schließen.",
  },
  {
    name: websiteHost,
    en: "stores the daily backups of the inbox in the European Union. We encrypt them before they get there, and Cloudflare does not have the key.",
    de: "speichert die täglichen Sicherungen des Posteingangs in der Europäischen Union. Wir verschlüsseln sie vorher, und Cloudflare hat den Schlüssel nicht.",
  },
];

export const crateUrl = `https://crates.io/crates/${site.crate}`;
export const apiDocsUrl = `https://docs.rs/${site.crate}`;
