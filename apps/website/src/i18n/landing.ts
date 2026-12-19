export type LandingLocale = 'en' | 'es';

export type FeatureIcon = 'approve-check' | 'puzzle' | 'magnifier' | 'padlock';

export type LandingContent = {
  eyebrow: string;
  titleLead: string;
  titleAccent: string;
  description: string;
  primaryCta: string;
  secondaryCta: string;
  meta: string[];
  harborAria: string;
  platformsLabel: string;
  copyLabel: string;
  copiedLabel: string;
  copyFailedLabel: string;
  copyInstallLabel: string;
  stats: { value: string; label: string }[];
  featuresEyebrow: string;
  featuresTitle: string;
  featuresLead: string;
  features: { icon: FeatureIcon; title: string; body: string }[];
  maritimeEyebrow: string;
  maritimeTitle: string;
  maritimeLead: string;
  maritime: { icon: 'ocean' | 'ship' | 'warehouse' | 'port'; title: string; body: string }[];
  workflowEyebrow: string;
  workflowTitle: string;
  workflowLead: string;
  workflow: { number: string; title: string; body: string; command: string }[];
  quickstartEyebrow: string;
  quickstartTitle: string;
  quickstartLead: string;
  installComment: string;
  installCommand: string;
  docsTitle: string;
  docs: { title: string; description: string; href: string }[];
  footerNote: string;
  footerLinks: { label: string; href: string }[];
};

export const landingContent: Record<LandingLocale, LandingContent> = {
  en: {
    eyebrow: 'Open source · MIT · Built with Rust',
    titleLead: 'All packages.',
    titleAccent: 'One port.',
    description:
      'Porto is a local, framework-aware package integration CLI. Add, inspect, and integrate dependencies across PHP, JavaScript, Rust, and Go while native package managers keep control of resolution, manifests, and lockfiles.',
    primaryCta: 'Get started',
    secondaryCta: 'Explore integrations',
    meta: ['No account', 'No telemetry', 'Local-first'],
    harborAria:
      'Animated harbor with package manager ships — composer, npm, pnpm, yarn, bun, cargo, and go — sailing toward the port of Porto.',
    platformsLabel: 'Available for',
    copyLabel: 'Copy',
    copiedLabel: 'Copied',
    copyFailedLabel: 'Copy failed',
    copyInstallLabel: 'Copy installation command',
    stats: [
      { value: '7', label: 'native package managers' },
      { value: '4', label: 'ecosystems, one CLI' },
      { value: '0', label: 'accounts or telemetry' },
      { value: 'MIT', label: 'open source license' },
    ],
    featuresEyebrow: 'Why Porto',
    featuresTitle: 'Integration without giving up control.',
    featuresLead:
      'Porto sits between your project and its native tools. It plans the work, shows the changes, and only runs what you approve.',
    features: [
      {
        icon: 'approve-check',
        title: 'Native managers stay in charge',
        body: 'Composer, npm, pnpm, Yarn, Bun, Cargo, and Go Modules still resolve and install packages. Porto delegates to them and never edits lockfiles by hand.',
      },
      {
        icon: 'puzzle',
        title: 'Framework-aware recipes',
        body: 'Integration Recipes are typed JSON files that describe configuration, registration, initialization, and verification — not arbitrary shell scripts.',
      },
      {
        icon: 'magnifier',
        title: 'Preview before you change',
        body: 'Every integration starts with a plan. --dry-run shows native commands and file edits first, and sensitive steps ask for explicit approval.',
      },
      {
        icon: 'padlock',
        title: 'Signed and local-first',
        body: 'The official recipe catalog is verified with Ed25519 signatures and cached locally. No account, backend, or telemetry is required.',
      },
    ],
    maritimeEyebrow: 'The port metaphor',
    maritimeTitle: 'The internet is an ocean. Your project is the warehouse.',
    maritimeLead:
      'Packages travel across a vast, open sea. Porto is the port that receives every delivery and brings it safely into your project.',
    maritime: [
      {
        icon: 'ocean',
        title: 'The ocean',
        body: 'The open internet: registries, source archives, and remote recipe catalogs.',
      },
      {
        icon: 'ship',
        title: 'The ships',
        body: 'Native package managers navigate the sea: Composer, npm, pnpm, Yarn, Bun, Cargo, and Go Modules.',
      },
      {
        icon: 'warehouse',
        title: 'The warehouse',
        body: 'Your project, with its own manifests, lockfiles, and framework conventions.',
      },
      {
        icon: 'port',
        title: 'The port',
        body: 'Porto receives incoming packages, verifies the manifest, docks them through typed recipes, and delivers them inside your warehouse.',
      },
    ],
    workflowEyebrow: 'One workflow',
    workflowTitle: 'From messy setup to a verified integration.',
    workflowLead: 'Keep your native tooling. Add a predictable layer for the last mile.',
    workflow: [
      {
        number: '01',
        title: 'Detect',
        body: 'Inspect the project and native tools before touching anything.',
        command: 'porto detect',
      },
      {
        number: '02',
        title: 'Preview',
        body: 'Review the exact native commands and file changes in a read-only plan.',
        command: 'porto integrate tailwindcss --dry-run',
      },
      {
        number: '03',
        title: 'Apply',
        body: 'Approve the plan in a terminal and let Porto apply and verify the integration.',
        command: 'porto integrate tailwindcss',
      },
    ],
    quickstartEyebrow: 'Quick start',
    quickstartTitle: 'Install Porto and try a preview.',
    quickstartLead:
      'Compiled binaries are available for Linux x86_64/arm64, macOS x86_64/arm64, and Windows x64. The installer verifies the SHA-256 checksum before installing.',
    installComment: '# Linux x86_64/arm64 and macOS x86_64/arm64',
    installCommand: 'curl -fsSL https://getporto.dev/install | sh',
    docsTitle: 'Read the documentation',
    docs: [
      {
        title: 'Getting started',
        description: 'Install Porto, detect projects, and run your first commands.',
        href: '/getting-started/',
      },
      {
        title: 'Integration workflow',
        description: 'Explore 320 recipes across Astro, Next.js, Express, NestJS, Fastify, Laravel, Rust, and Go.',
        href: '/integrations/',
      },
      {
        title: 'GitHub repository',
        description: 'Source code, issues, releases, and contribution guide.',
        href: 'https://github.com/getporto/porto',
      },
    ],
    footerNote: 'Open source · MIT License · Built with Rust',
    footerLinks: [
      { label: 'Documentation', href: '/getting-started/' },
      { label: 'GitHub', href: 'https://github.com/getporto/porto' },
      { label: 'Community recipes', href: 'https://github.com/getporto/recipes' },
    ],
  },
  es: {
    eyebrow: 'Código abierto · MIT · Hecho en Rust',
    titleLead: 'Todos los paquetes.',
    titleAccent: 'Un solo puerto.',
    description:
      'Porto es un CLI local de integración de paquetes consciente del framework. Añade, inspecciona e integra dependencias en PHP, JavaScript, Rust y Go mientras Composer, npm, pnpm, Yarn, Bun, Cargo y Go Modules mantienen el control de la resolución, los manifiestos y los lockfiles.',
    primaryCta: 'Empezar',
    secondaryCta: 'Ver integraciones',
    meta: ['Sin cuenta', 'Sin telemetría', 'Local-first'],
    harborAria:
      'Puerto animado con barcos de gestores de paquetes — composer, npm, pnpm, yarn, bun, cargo y go — navegando hacia el puerto de Porto.',
    platformsLabel: 'Disponible para',
    copyLabel: 'Copiar',
    copiedLabel: 'Copiado',
    copyFailedLabel: 'Error al copiar',
    copyInstallLabel: 'Copiar comando de instalación',
    stats: [
      { value: '7', label: 'gestores de paquetes nativos' },
      { value: '4', label: 'ecosistemas, un solo CLI' },
      { value: '0', label: 'cuentas ni telemetría' },
      { value: 'MIT', label: 'licencia open source' },
    ],
    featuresEyebrow: 'Por qué Porto',
    featuresTitle: 'Integración sin perder el control.',
    featuresLead:
      'Porto se sitúa entre tu proyecto y sus herramientas nativas. Planifica el trabajo, muestra los cambios y solo ejecuta lo que apruebas.',
    features: [
      {
        icon: 'approve-check',
        title: 'Los gestores nativos siguen al mando',
        body: 'Composer, npm, pnpm, Yarn, Bun, Cargo y Go Modules siguen resolviendo e instalando paquetes. Porto delega en ellos y nunca edita los lockfiles a mano.',
      },
      {
        icon: 'puzzle',
        title: 'Recetas conscientes del framework',
        body: 'Las Integration Recipes son archivos JSON tipados que describen configuración, registro, inicialización y verificación, no scripts de shell arbitrarios.',
      },
      {
        icon: 'magnifier',
        title: 'Previsualiza antes de cambiar',
        body: 'Cada integración empieza con un plan. --dry-run muestra primero los comandos nativos y las ediciones de archivos, y los pasos sensibles piden aprobación explícita.',
      },
      {
        icon: 'padlock',
        title: 'Firmado y local-first',
        body: 'El catálogo oficial de recetas se verifica con firmas Ed25519 y se cachea localmente. No necesita cuenta, backend ni telemetría.',
      },
    ],
    maritimeEyebrow: 'La metáfora del puerto',
    maritimeTitle: 'Internet es un océano. Tu proyecto es un almacén.',
    maritimeLead:
      'Los paquetes viajan por un mar abierto. Porto es el puerto que recibe cada entrega y la lleva a salvo hasta tu proyecto.',
    maritime: [
      {
        icon: 'ocean',
        title: 'El océano',
        body: 'Internet: registros, archivos fuente y catálogos remotos de recetas.',
      },
      {
        icon: 'ship',
        title: 'Los buques',
        body: 'Los gestores de paquetes nativos navegan el mar: Composer, npm, pnpm, Yarn, Bun, Cargo y Go Modules.',
      },
      {
        icon: 'warehouse',
        title: 'El almacén',
        body: 'Tu proyecto, con sus propios manifiestos, lockfiles y convenciones de framework.',
      },
      {
        icon: 'port',
        title: 'El puerto',
        body: 'Porto recibe los paquetes, comprueba el manifiesto, los atraca con recetas tipadas y los entrega dentro de tu almacén.',
      },
    ],
    workflowEyebrow: 'Un flujo de trabajo',
    workflowTitle: 'De una configuración caótica a una integración verificada.',
    workflowLead: 'Conserva tus herramientas nativas. Añade una capa predecible para el último paso.',
    workflow: [
      {
        number: '01',
        title: 'Detectar',
        body: 'Inspecciona el proyecto y las herramientas nativas antes de tocar nada.',
        command: 'porto detect',
      },
      {
        number: '02',
        title: 'Previsualizar',
        body: 'Revisa los comandos nativos exactos y los cambios de archivos en un plan de solo lectura.',
        command: 'porto integrate tailwindcss --dry-run',
      },
      {
        number: '03',
        title: 'Aplicar',
        body: 'Aprueba el plan en una terminal y deja que Porto aplique y verifique la integración.',
        command: 'porto integrate tailwindcss',
      },
    ],
    quickstartEyebrow: 'Inicio rápido',
    quickstartTitle: 'Instala Porto y prueba una previsualización.',
    quickstartLead:
      'Hay binarios compilados para Linux x86_64/arm64, macOS x86_64/arm64 y Windows x64. El instalador verifica el checksum SHA-256 antes de instalar.',
    installComment: '# Linux x86_64/arm64 y macOS x86_64/arm64',
    installCommand: 'curl -fsSL https://getporto.dev/install | sh',
    docsTitle: 'Lee la documentación',
    docs: [
      {
        title: 'Primeros pasos',
        description: 'Instala Porto, detecta proyectos y ejecuta tus primeros comandos.',
        href: '/es/getting-started/',
      },
      {
        title: 'Flujo de integración',
        description: 'Explora 320 recetas para Astro, Next.js, Express, NestJS, Fastify, Laravel, Rust y Go.',
        href: '/es/integrations/',
      },
      {
        title: 'Repositorio en GitHub',
        description: 'Código fuente, issues, releases y guía de contribución.',
        href: 'https://github.com/getporto/porto',
      },
    ],
    footerNote: 'Código abierto · Licencia MIT · Hecho en Rust',
    footerLinks: [
      { label: 'Documentación', href: '/es/getting-started/' },
      { label: 'GitHub', href: 'https://github.com/getporto/porto' },
      { label: 'Recetas de la comunidad', href: 'https://github.com/getporto/recipes' },
    ],
  },
};
