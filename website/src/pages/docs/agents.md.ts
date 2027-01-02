/** The same page as plain text, because agents often read addresses without a browser. */
import type { APIRoute } from "astro";
import { getEntry } from "astro:content";
import { site } from "../../site";

export const GET: APIRoute = async () => {
  const { data, body } = (await getEntry("docs", "agents"))!;
  const text = body!.replaceAll("](/", `](${site.url}/`);
  return new Response(`# ${data.title}\n\n${text}`);
};
