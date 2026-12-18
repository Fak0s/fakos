/** @type {import('@docusaurus/plugin-content-docs').SidebarsConfig} */
const sidebars = {
  docs: [
    'intro',
    {
      type: 'category',
      label: 'Getting started',
      collapsed: false,
      items: ['installation', 'screen', 'navigation', 'contexts'],
    },
    {
      type: 'category',
      label: 'Cluster',
      collapsed: false,
      items: [
        'metrics',
        'pods',
        'storage',
        'certificates',
        'resources',
        'debugging',
      ],
    },
    {
      type: 'category',
      label: 'Logs',
      collapsed: false,
      items: ['logs', 'log-compare'],
    },
    {
      type: 'category',
      label: 'Reference',
      collapsed: false,
      items: ['configuration', 'troubleshooting', 'security'],
    },
    {
      type: 'category',
      label: 'Project',
      collapsed: false,
      items: ['contributing', 'publish'],
    },
  ],
};

export default sidebars;
