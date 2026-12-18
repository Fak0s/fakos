const organizationName = process.env.ORGANIZATION_NAME || 'Fak0s';
const projectName = process.env.PROJECT_NAME || 'fakos';
const userSite = projectName.endsWith('.github.io');

/** @type {import('@docusaurus/types').Config} */
const config = {
  title: 'Fakos',
  tagline: 'A terminal UI for Kubernetes',
  favicon: 'img/favicon.svg',
  url: process.env.DOCUSAURUS_URL || `https://${organizationName}.github.io`,
  baseUrl: process.env.DOCUSAURUS_BASE_URL || (userSite ? '/' : `/${projectName}/`),
  organizationName,
  projectName,
  trailingSlash: false,
  onBrokenLinks: 'throw',
  onBrokenMarkdownLinks: 'warn',
  i18n: {
    defaultLocale: 'en',
    locales: ['en'],
  },
  presets: [
    [
      'classic',
      {
        docs: {
          sidebarPath: './sidebars.js',
          routeBasePath: 'docs',
        },
        blog: false,
        theme: {
          customCss: './src/css/custom.css',
        },
      },
    ],
  ],
  themeConfig: {
    colorMode: {
      defaultMode: 'dark',
      respectPrefersColorScheme: true,
    },
    navbar: {
      title: 'Fakos',
      logo: {
        alt: 'Fakos',
        src: 'img/logo.svg',
      },
      items: [
        {
          type: 'docSidebar',
          sidebarId: 'docs',
          position: 'left',
          label: 'Docs',
        },
        {
          to: '/docs/installation',
          label: 'Install',
          position: 'left',
        },
        {
          to: '/docs/logs',
          label: 'Logs',
          position: 'left',
        },
      ],
    },
    footer: {
      style: 'dark',
      links: [
        {
          title: 'Docs',
          items: [
            {label: 'Installation', to: '/docs/installation'},
            {label: 'Logs', to: '/docs/logs'},
            {label: 'Configuration', to: '/docs/configuration'},
          ],
        },
        {
          title: 'Project',
          items: [
            {label: 'Contributing', to: '/docs/contributing'},
            {label: 'Security', to: '/docs/security'},
            {label: 'Publish this site', to: '/docs/publish'},
          ],
        },
      ],
      copyright: `Copyright © ${new Date().getFullYear()} Fakos contributors. MIT License.`,
    },
    prism: {
      additionalLanguages: ['bash', 'toml'],
    },
  },
};

export default config;
