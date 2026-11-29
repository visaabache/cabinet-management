# Mizan website

Static site in Arabic (`/`) and French (`/fr/`), built with `node build.mjs` into `dist/`
(no dependencies). Settings in `site.config.json`:

- `domain`: the site's domain (e.g. `mizan.ma`), used for canonical, hreflang, sitemap and
  social preview URLs. Leave empty until the domain is connected.
- `download_url`: the latest Windows installer, published by CI to the public
  `visaabache/mizan-releases` repository on each version tag.
- `whatsapp` (digits with country code, e.g. `212600000000`) and `email`: contact buttons
  appear when set.

Screenshots in `src/img/` come from the real app with made-up data.
