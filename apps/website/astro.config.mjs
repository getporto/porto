import { defineConfig } from 'astro/config';
import starlight from '@astrojs/starlight';
import tailwindcss from '@tailwindcss/vite';

export default defineConfig({
  site: 'https://getporto.dev',
  vite: {
    plugins: [tailwindcss()],
  },
  integrations: [
    starlight({
      title: 'Porto',
      description: 'All packages. One port.',
      favicon: '/favicon.svg',
      customCss: ['./src/styles/porto.css'],
      components: {
        SiteTitle: './src/components/SiteTitle.astro',
      },
      locales: {
        root: { label: 'English', lang: 'en' },
        es: { label: 'Español', lang: 'es' },
      },
      defaultLocale: 'root',
      head: [
        {
          tag: 'meta',
          attrs: { name: 'theme-color', content: '#0d1117', media: '(prefers-color-scheme: dark)' },
        },
        {
          tag: 'meta',
          attrs: { name: 'theme-color', content: '#f0f6fc', media: '(prefers-color-scheme: light)' },
        },
      ],
      social: [
        { icon: 'github', label: 'GitHub', href: 'https://github.com/getporto/porto' },
      ],
      sidebar: [
        {
          label: 'Introduction',
          translations: { es: 'Introducción' },
          items: [
            {
              label: 'Getting started',
              translations: { es: 'Primeros pasos' },
              slug: 'getting-started',
            },
            {
              label: 'Example projects',
              translations: { es: 'Proyectos de ejemplo' },
              slug: 'examples',
            },
            {
              label: 'Integration workflow',
              translations: { es: 'Flujo de integración' },
              slug: 'integrations',
            },
          ],
        },
        {
          label: 'Command reference',
          translations: { es: 'Referencia de comandos' },
          items: [
            {
              label: 'Project',
              translations: { es: 'Proyecto' },
              items: [
                { label: 'detect', slug: 'commands/detect' },
                { label: 'doctor', slug: 'commands/doctor' },
                { label: 'list', slug: 'commands/list' },
              ],
            },
            {
              label: 'Dependencies',
              translations: { es: 'Dependencias' },
              items: [
                { label: 'add', slug: 'commands/add' },
                { label: 'remove', slug: 'commands/remove' },
                { label: 'install', slug: 'commands/install' },
                { label: 'update', slug: 'commands/update' },
                { label: 'outdated', slug: 'commands/outdated' },
                { label: 'audit', slug: 'commands/audit' },
              ],
            },
            {
              label: 'Integrations & recipes',
              translations: { es: 'Integraciones y recetas' },
              items: [
                { label: 'integrate', slug: 'commands/integrate' },
                { label: 'search', slug: 'commands/search' },
                { label: 'recipe', slug: 'commands/recipe' },
              ],
            },
            {
              label: 'Maintenance',
              translations: { es: 'Mantenimiento' },
              items: [
                { label: 'self-update', slug: 'commands/self-update' },
                { label: 'uninstall', slug: 'commands/uninstall' },
              ],
            },
          ],
        },
        {
          label: 'GitHub',
          link: 'https://github.com/getporto/porto',
        },
        {
          label: 'Community recipes',
          translations: { es: 'Recetas de la comunidad' },
          link: 'https://github.com/getporto/recipes',
        },
      ],
    }),
  ],
});
