/** Tickets and pictures written by tools/website-demo. */
import type { ImageMetadata } from "astro";
import data from "./scenes.json";

export const COMMENT = "COMMENT";
export const EXAMPLE = {
  element: "Save chagnes",
  kind: "Wording",
  comment: 'Typo: should be "Save changes"',
};
export const KINDS = ["Bug", "Wording", "Layout", "Idea"];

const pictures = import.meta.glob<{ default: ImageMetadata }>("./*.png", { eager: true });

export function picture(name: string): ImageMetadata {
  const found = pictures[`./${name}`];
  if (!found) throw new Error(`No picture ${name}. Run tools/website-demo again.`);
  return found.default;
}

export type SceneName = keyof typeof data;
export type Pick = (typeof data)["wide"]["elements"][number];

export const scenes = data;

/** The place to look first: the innermost call outside shared helpers. */
export function mainSource(pick: Pick) {
  const { source } = pick.ticket.elements[0];
  return source.find((s) => !s.shared_helper) ?? source[0];
}

export function helperSource(pick: Pick) {
  return pick.ticket.elements[0].source.find((s) => s.shared_helper);
}

export function example(scene: SceneName): Pick {
  const found = scenes[scene].elements.find(
    (e) => e.ticket.elements[0].label === EXAMPLE.element,
  );
  if (!found) throw new Error(`The demo app has no “${EXAMPLE.element}” any more.`);
  return found;
}
