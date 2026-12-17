import { defineConfig } from 'astro/config';
import starlight from '@astrojs/starlight';

export default defineConfig({
  site: 'https://getporto.dev',
  integrations: [
    starlight({
      title: 'Porto',
      favicon: '/favicon.svg',
      customCss: ['./src/styles/porto.css'],
      components: {
        SiteTitle: './src/components/SiteTitle.astro',
      },
      sidebar: [{ label: 'Getting started', slug: 'getting-started' }],
    }),
  ],
});
