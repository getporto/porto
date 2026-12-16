import { defineConfig } from 'astro/config';
import starlight from '@astrojs/starlight';
export default defineConfig({ site: 'https://getporto.dev', integrations: [starlight({ title: 'Porto', sidebar: [{ label: 'Getting started', slug: 'getting-started' }] })] });
