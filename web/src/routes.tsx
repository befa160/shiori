import type { RouteObject } from 'react-router'
import { AccountPage } from '@/account/AccountPage'
import { AccountsPage } from '@/admin/Accounts'
import { AuthGate } from '@/auth/AuthGate'
import { AdminOnly } from '@/auth/AdminOnly'
import { InvitePage } from '@/auth/InvitePage'
import { LibraryPage } from '@/browse/LibraryPage'
import { SeriesPage } from '@/browse/SeriesPage'
import { WithId } from '@/browse/Parts'
import { HealthPage } from '@/admin/Health'
import { CollectionPage, CollectionsPage } from '@/collections/Collections'
import { ScanPage, ScansPage } from '@/admin/Scans'
import { HomePage } from '@/library/HomePage'
import { DownloadsPage } from '@/offline/DownloadsPage'
import { SeriesBrowse } from '@/library/SeriesBrowse'
import { StatsPage } from '@/stats/StatsPage'
import { AdminPage } from '@/pages/AdminPage'
import { Layout } from '@/pages/Layout'
import { LoadFailed, NotFound } from '@/pages/NotFound'

// Tout passe par la garde : installation, connexion, mot de passe provisoire (lot 7.7).
export const routes: RouteObject[] = [
  // Lien d'invitation : s'ouvre sans session, hors de la garde (lot 1.4b).
  { path: '/invite/:token', element: <InvitePage /> },
  {
    element: <AuthGate />,
    children: [
      // Plein écran, hors du cadre commun.
      // Chargé à l'ouverture d'un tome seulement (son code, le virtualiseur, le curseur…) :
      // l'écran d'accueil s'affiche sans lui.
      {
        path: '/read/:volumeId',
        lazy: async () => ({ Component: (await import('@/reader/Reader')).ReaderRoute }),
        // Le temps de charger le lecteur : l'écran noir du lecteur, rien d'autre.
        HydrateFallback: () => <div className="fixed inset-0 bg-black" />,
        ErrorBoundary: LoadFailed,
      },
      {
        path: '/',
        element: <Layout />,
        // Une erreur d'affichage montre un écran traduit avec « Recharger », jamais celui, en
        // anglais, de React Router.
        ErrorBoundary: LoadFailed,
        children: [
          { index: true, element: <HomePage /> },
          { path: 'libraries/:id', element: <WithId>{(id) => <LibraryPage id={id} />}</WithId> },
          { path: 'series', element: <SeriesBrowse /> },
          // Même écran, champ de recherche au focus ; `key` : passer de l'un à l'autre le remonte.
          { path: 'search', element: <SeriesBrowse key="search" search /> },
          { path: 'series/:id', element: <WithId>{(id) => <SeriesPage id={id} />}</WithId> },
          { path: 'collections', element: <CollectionsPage /> },
          { path: 'collections/:id', element: <WithId>{(id) => <CollectionPage id={id} />}</WithId> },
          { path: 'downloads', element: <DownloadsPage /> },
          { path: 'stats', element: <StatsPage /> },
          { path: 'account', element: <AccountPage /> },
          {
            element: <AdminOnly />,
            children: [
              { path: 'admin', element: <AdminPage /> },
              { path: 'admin/users', element: <AccountsPage /> },
              { path: 'admin/scans', element: <ScansPage /> },
              { path: 'admin/health', element: <HealthPage /> },
              { path: 'admin/scans/:id', element: <WithId>{(id) => <ScanPage id={id} />}</WithId> },
            ],
          },
          { path: '*', element: <NotFound /> },
        ],
      },
    ],
  },
]
