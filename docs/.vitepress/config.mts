import { defineConfig, type DefaultTheme } from 'vitepress'

const repo = 'https://github.com/befa160/shiori'

/** Barre latérale d'une langue ; `p` : préfixe (`''` pour l'anglais, `/fr` pour le français). */
function sidebar(p: string, t: Record<string, string>): DefaultTheme.Sidebar {
  const guide = [
    { text: t.guide, items: [
      { text: t.firstSteps, link: `${p}/guide/` },
      { text: t.libraries, link: `${p}/guide/libraries` },
      { text: t.reading, link: `${p}/guide/reading` },
      { text: t.metadata, link: `${p}/guide/metadata` },
      { text: t.scans, link: `${p}/guide/scans` },
      { text: t.diagnostics, link: `${p}/guide/diagnostics` },
      { text: t.accounts, link: `${p}/guide/accounts` },
      { text: t.settings, link: `${p}/guide/settings` },
      { text: t.otherApps, link: `${p}/guide/other-apps` },
    ] },
  ]
  const install = [
    { text: t.installation, items: [
      { text: t.quickStart, link: `${p}/installation/` },
      { text: t.configuration, link: `${p}/installation/configuration` },
      { text: t.network, link: `${p}/installation/network` },
      { text: t.backup, link: `${p}/installation/backup` },
      { text: t.troubleshooting, link: `${p}/installation/troubleshooting` },
    ] },
  ]
  const technical = [
    { text: t.technical, items: [
      { text: t.overview, link: `${p}/technical/` },
      { text: 'Backend', link: `${p}/technical/backend` },
      { text: t.archives, link: `${p}/technical/archives` },
      { text: t.database, link: `${p}/technical/database` },
      { text: 'Frontend', link: `${p}/technical/frontend` },
      { text: t.security, link: `${p}/technical/security` },
      { text: t.quality, link: `${p}/technical/quality` },
    ] },
    { text: t.api, collapsed: false, items: [
      { text: t.conventions, link: `${p}/api/` },
      { text: t.auth, link: `${p}/api/auth` },
      { text: t.account, link: `${p}/api/account` },
      { text: t.users, link: `${p}/api/users` },
      { text: t.libraries, link: `${p}/api/libraries` },
      { text: t.series, link: `${p}/api/series` },
      { text: t.volumes, link: `${p}/api/volumes` },
      { text: t.metadata, link: `${p}/api/metadata` },
      { text: 'Scans', link: `${p}/api/scans` },
      { text: t.health, link: `${p}/api/health` },
      { text: t.settings, link: `${p}/api/settings` },
      { text: t.backup, link: `${p}/api/backups` },
      { text: 'OPDS', link: `${p}/api/opds` },
      { text: 'KOReader', link: `${p}/api/koreader` },
      { text: 'Komga (Mihon)', link: `${p}/api/komga` },
    ] },
    { text: t.development, items: [{ text: t.contributing, link: `${p}/development/` }] },
  ]
  return {
    [`${p}/guide/`]: guide,
    [`${p}/installation/`]: install,
    [`${p}/technical/`]: technical,
    [`${p}/api/`]: technical,
    [`${p}/development/`]: technical,
  }
}

const site = 'https://befa160.github.io/shiori/'
const titles = {
  fr: 'Shiori — lecteur manga, BD et webtoon auto-hébergé en Rust',
  en: 'Shiori — self-hosted manga, comic and webtoon reader in Rust',
}
const descriptions = {
  fr: 'Lecteur manga, BD et webtoon auto-hébergé en Rust : CBZ, CBR, PDF, PWA hors ligne, multi-comptes, métadonnées AniList et MangaDex. Alternative à Kavita.',
  en: 'Self-hosted manga, comic and webtoon reader in Rust: CBZ, CBR, PDF, offline PWA, multi-user, AniList and MangaDex metadata. A Kavita alternative.',
}

const fr = {
  guide: 'Guide', firstSteps: 'Premiers pas', libraries: 'Bibliothèques', reading: 'Lire', metadata: 'Métadonnées',
  scans: 'Scans, surveillance, santé', diagnostics: 'Codes de diagnostic', accounts: 'Comptes et sécurité', settings: 'Réglages',
  otherApps: 'Autres applications',
  installation: 'Installation', quickStart: 'Démarrage rapide', configuration: 'Configuration', network: 'Réseau et HTTPS',
  backup: 'Sauvegardes', troubleshooting: 'En cas de problème', technical: 'Technique', overview: "Vue d'ensemble",
  archives: 'Archives et scan', database: 'Base de données', security: 'Sécurité', quality: 'Tests, CI, versions',
  api: 'Référence API', conventions: 'Conventions', auth: 'Authentification', account: 'Compte', users: 'Comptes (admin)',
  series: 'Séries', volumes: 'Tomes et pages', health: 'Santé', development: 'Développement', contributing: 'Contribuer',
}
const en = {
  guide: 'Guide', firstSteps: 'First steps', libraries: 'Libraries', reading: 'Reading', metadata: 'Metadata',
  scans: 'Scans, watching, health', diagnostics: 'Diagnostic codes', accounts: 'Accounts and security', settings: 'Settings',
  otherApps: 'Other apps',
  installation: 'Installation', quickStart: 'Quick start', configuration: 'Configuration', network: 'Network and HTTPS',
  backup: 'Backups', troubleshooting: 'Troubleshooting', technical: 'Technical', overview: 'Overview',
  archives: 'Archives and scan', database: 'Database', security: 'Security', quality: 'Tests, CI, versions',
  api: 'API reference', conventions: 'Conventions', auth: 'Authentication', account: 'Account', users: 'Accounts (admin)',
  series: 'Series', volumes: 'Volumes and pages', health: 'Health', development: 'Development', contributing: 'Contributing',
}

export default defineConfig({
  title: 'Shiori',
  base: '/shiori/',
  cleanUrls: true,
  // Note de conception citée par CLAUDE.md et le code, gardée hors du site.
  srcExclude: ['cbr.md'],
  // http://localhost:7878 : l'adresse de Shiori chez le lecteur, pas une page du site.
  ignoreDeadLinks: 'localhostLinks',
  lastUpdated: true,
  // sitemap.xml, à déclarer dans la Search Console ; le chemin de `base` doit y être répété.
  sitemap: { hostname: site },
  head: [
    ['link', { rel: 'icon', type: 'image/svg+xml', href: '/shiori/favicon.svg' }],
    // Propriété du site dans la Search Console de Google : la retirer annule la validation.
    // Les pages anglaises étaient sous /en/ jusqu'en 1.6.1 : une ancienne adresse mène à la même page.
    ['script', {}, "if (location.pathname.startsWith('/shiori/en/')) location.replace(location.pathname.replace('/shiori/en/', '/shiori/') + location.hash)"],
    ['meta', { name: 'google-site-verification', content: 'PXc6BXKddfBGXGqFrraDuoJqUL5qbDnoPLSymlzTpaI' }],
  ],
  // Adresse canonique et aperçu de partage (Open Graph, Twitter) de chaque page.
  transformHead({ pageData, title, description }) {
    if (pageData.isNotFound) return
    const path = pageData.relativePath.replace(/(^|\/)index\.md$/, '$1').replace(/\.md$/, '')
    const url = site + path
    const french = path.startsWith('fr/')
    return [
      ['link', { rel: 'canonical', href: url }],
      ['meta', { property: 'og:type', content: 'website' }],
      ['meta', { property: 'og:site_name', content: 'Shiori' }],
      ['meta', { property: 'og:title', content: title }],
      ['meta', { property: 'og:description', content: description }],
      ['meta', { property: 'og:url', content: url }],
      ['meta', { property: 'og:image', content: `${site}og.png` }],
      ['meta', { property: 'og:image:width', content: '1200' }],
      ['meta', { property: 'og:image:height', content: '630' }],
      ['meta', { property: 'og:locale', content: french ? 'fr_FR' : 'en_US' }],
      ['meta', { name: 'twitter:card', content: 'summary_large_image' }],
      ['meta', { name: 'twitter:title', content: title }],
      ['meta', { name: 'twitter:description', content: description }],
      ['meta', { name: 'twitter:image', content: `${site}og.png` }],
    ]
  },
  markdown: {
    // ```mermaid → composant rendu dans le navigateur (theme/Mermaid.vue).
    config(md) {
      const fence = md.renderer.rules.fence!
      md.renderer.rules.fence = (tokens, idx, options, env, self) => {
        const token = tokens[idx]
        if (token.info.trim() !== 'mermaid') return fence(tokens, idx, options, env, self)
        return `<ClientOnly><Mermaid code="${encodeURIComponent(token.content)}" /></ClientOnly>`
      }
    },
  },
  themeConfig: {
    // Le titre long des moteurs de recherche reste hors de la barre du haut.
    siteTitle: 'Shiori',
    logo: { light: '/logo-light.svg', dark: '/logo.svg' },
    socialLinks: [{ icon: 'github', link: repo }],
    search: {
      provider: 'local',
      options: {
        locales: {
          fr: {
            translations: {
              button: { buttonText: 'Rechercher', buttonAriaLabel: 'Rechercher' },
              modal: {
                noResultsText: 'Aucun résultat pour',
                resetButtonTitle: 'Effacer la recherche',
                footer: { selectText: 'choisir', navigateText: 'naviguer', closeText: 'fermer' },
              },
            },
          },
        },
      },
    },
  },
  locales: {
    root: {
      label: 'English',
      lang: 'en',
      // Titre complet sur l'accueil seulement ; les autres pages : « Page | Shiori ».
      title: titles.en,
      titleTemplate: 'Shiori',
      description: descriptions.en,
      themeConfig: {
        nav: [
          { text: 'Guide', link: '/guide/' },
          { text: 'Installation', link: '/installation/' },
          { text: 'Technical', link: '/technical/' },
          { text: 'API', link: '/api/' },
        ],
        sidebar: sidebar('', en),
        editLink: { pattern: `${repo}/edit/main/docs/:path`, text: 'Edit this page on GitHub' },
        outline: { level: [2, 3] },
        footer: { message: 'Released under the MIT license.', copyright: 'Shiori' },
      },
    },
    fr: {
      label: 'Français',
      lang: 'fr',
      link: '/fr/',
      title: titles.fr,
      titleTemplate: 'Shiori',
      description: descriptions.fr,
      themeConfig: {
        nav: [
          { text: 'Guide', link: '/fr/guide/' },
          { text: 'Installation', link: '/fr/installation/' },
          { text: 'Technique', link: '/fr/technical/' },
          { text: 'API', link: '/fr/api/' },
        ],
        sidebar: sidebar('/fr', fr),
        editLink: { pattern: `${repo}/edit/main/docs/:path`, text: 'Modifier cette page sur GitHub' },
        docFooter: { prev: 'Page précédente', next: 'Page suivante' },
        outline: { label: 'Sur cette page', level: [2, 3] },
        lastUpdated: { text: 'Mise à jour' },
        returnToTopLabel: 'Retour en haut',
        sidebarMenuLabel: 'Menu',
        darkModeSwitchLabel: 'Apparence',
        lightModeSwitchTitle: 'Thème clair',
        darkModeSwitchTitle: 'Thème sombre',
        langMenuLabel: 'Langue',
        notFound: { title: 'Page introuvable', quote: "Cette page n'existe pas.", linkText: "Retour à l'accueil" },
        footer: { message: 'Publié sous licence MIT.', copyright: 'Shiori' },
      },
    },
  },
})
