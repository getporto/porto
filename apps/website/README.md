# Website
The bilingual documentation site uses Astro 7 and Starlight. English content is served at `/` and Spanish content at `/es/`; Starlight provides the language selector, light/dark themes, and search. Product and architecture decisions live in the [repository documentation](../../README.md); website copy distinguishes available commands from planned integrations. The site documents offline recipe validation, `porto search`, signed remote recipe catalogs, and uses Porto brand tokens in `src/styles/porto.css`.

Requires Node.js 22.23.4 or newer. Validated on Linux with Node.js 22.23.5 and pnpm 12.29.0:

```sh
pnpm install --frozen-lockfile
pnpm build
```

Output is written to `dist/`. The project supplies `pnpm-lock.yaml` for frozen installs. `pnpm-workspace.yaml` disables sharp's optional source-build script so sharp uses prebuilt binaries. It pins Starlight's transitive MDX to 8.1.5 while Starlight uses Satteri 0.4; MDX 8.2 requires Satteri 0.5. Remove the pin once Starlight supports that peer range. The pnpm release-age exception covers only Astro 7.5.2 and can be removed once that release satisfies the policy.

Current hosting: Vercel (Hobby plan) at https://getporto.dev, with `www.getporto.dev` redirecting to the apex and https://getporto-dev.vercel.app as the project URL. The project is `getporto-dev` in the `daljomars-projects` team. Vercel detects Astro and runs `pnpm build` with output directory `dist` from `apps/website`. `vercel.json` redirects `/install` to `install.ps1` for PowerShell user agents and to `install.sh` otherwise, with `/install.sh` and `/install.ps1` available directly. Deployment requires explicit approval:

```sh
pnpm dlx vercel@latest deploy --prod --project getporto-dev --scope daljomars-projects
```
