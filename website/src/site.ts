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
};

export const crateUrl = `https://crates.io/crates/${site.crate}`;
export const apiDocsUrl = `https://docs.rs/${site.crate}`;
