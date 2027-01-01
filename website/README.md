# Website

The start page, the docs and the legal pages. A static site built with [Astro](https://astro.build):
the result is plain HTML that any web host can serve.

```sh
npm install
npm run dev      # http://localhost:4321
npm run check    # types
npm run build    # into dist/
```

| What | Where |
|---|---|
| Name, tagline, addresses, hosting companies | `src/site.ts` |
| Logo | `src/components/Logo.astro`, `public/favicon.svg` |
| Start page | `src/pages/index.astro` |
| Free limits of the inbox | `src/site.ts` |
| Docs | `src/docs/*.md` |
| Changelog | `CHANGELOG.md` of the crate |
| Version and supported egui version | `Cargo.toml` of the crate |
| Colours and type | `src/styles/global.css` |

## The demo on the start page

`src/demo/` is generated. [`tools/website-demo`](../tools/website-demo) runs the demo app, picks every
element with the real Clicket and saves the tickets and pictures. Run it again after a change to the
demo app, the ticket format or the interface:

```sh
cargo run --release --manifest-path tools/website-demo/Cargo.toml
```

## Publishing

Cloudflare builds and serves the site from `main`, see `wrangler.jsonc`. Connect the repository under
Workers & Pages with root directory `website` and build command `PUBLISH=1 npm run build`.

Set these build variables there. With `PUBLISH=1` the build fails if one is missing, and the site stays as it
is.

| Variable | Example |
|---|---|
| `OPERATOR_NAME` | Full name of the person who runs the site |
| `OPERATOR_ADDRESS` | `Street 1\|12345 City\|Germany`, one line per part |
| `OPERATOR_EMAIL` | Address that somebody reads |
| `OPERATOR_PHONE` | Optional. `+49 30 123456`, a second way to reach that person |
| `TERMS_DATE` | `1 March 2027`, from when on the terms apply. Set it only after somebody has checked `src/pages/terms.astro` |

They appear on the public legal pages, but stay out of the history of this repository.
