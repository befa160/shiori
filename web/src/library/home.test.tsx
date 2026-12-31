import { act, fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, describe, expect, it, vi } from 'vitest'
import type { ContinueItem, Library, NewVolume, SeriesSummary, SeriesVolume } from '@/api/types'
import { json, mockApi, renderAt } from '@/test/render'
import { titleHue } from './titleHue'

afterEach(() => vi.unstubAllGlobals())

const libraries: Library[] = [
  { id: 1, name: 'Mangas', root: '/m', kind: 'manga', watch: true, series_count: 2, volume_count: 3 },
  { id: 2, name: 'Vide', root: '/v', kind: 'comics', watch: true, series_count: 0, volume_count: 0 },
]
const summary = {
  library_id: 1,
  volume_count: 2,
  read_count: 0,
  page_count: 30,
  pages_read: 0,
  reading_status: 'unread',
  publication_status: null,
  last_read_at: null, to_read_at: null,
  cover_page_id: null,
  resume_volume_id: null,
  missing_volumes: null,
  cover_image_id: null,
  alt_titles: [] as string[],
  authors: [] as string[],
  tags: [] as string[],
} as const
const series: SeriesSummary[] = [
  { ...summary, id: 7, name: 'Ancienne', created_at: '2026-01-01T00:00:00.000Z' },
  { ...summary, id: 8, name: 'Récente', created_at: '2026-11-01T00:00:00.000Z', cover_page_id: 'c8' },
]
const volume: SeriesVolume = {
  volume_id: 'v2',
  kind: 'volume',
  number: 2,
  number_end: null,
  status: 'ok',
  page_count: 180,
  cover_page_id: null,
  file_name: 'T02.cbz',
}
const reading: ContinueItem[] = [
  {
    series_id: 7,
    series_name: 'Ancienne',
    library_id: 1,
    updated_at: '2026-11-12T10:00:00.000Z',
    volume: { ...volume, progress: { page_id: 'p', ordinal: 44, page_count: 180, finished: false, updated_at: '' } },
  },
  { series_id: 8, series_name: 'Récente', library_id: 1, updated_at: '2026-11-11T10:00:00.000Z', volume: { ...volume, volume_id: 'v3', number: 3 } },
]

const api = (continueItems: ContinueItem[] = reading) => ({
  '/api/libraries': () => json(libraries),
  '/api/series': () => json(series),
  '/api/continue': () => json(continueItems),
})

describe('accueil', () => {
  it('propose de continuer la lecture : tome en cours à sa page, tome suivant', async () => {
    mockApi(api())
    renderAt('/')
    const section = within(await screen.findByRole('region', { name: 'Continuer la lecture' }))
    const current = await section.findByRole('link', { name: /Ancienne/ })
    expect(current).toHaveAttribute('href', '/read/v2')
    expect(current).toHaveTextContent('Tome 2 · 45 / 180')
    expect(within(current).getByRole('progressbar', { name: 'Progression de Tome 2' })).toHaveAttribute('aria-valuenow', '25')
    const next = section.getByRole('link', { name: /Récente/ })
    expect(next).toHaveAttribute('href', '/read/v3')
    expect(next).toHaveTextContent('Suivant')
    expect(within(next).queryByRole('progressbar')).toBeNull()
  })

  it('mène à la série par le menu d’une vignette de « Continuer la lecture »', async () => {
    mockApi(api())
    const { router } = renderAt('/')
    await userEvent.click(await screen.findByRole('button', { name: 'Actions pour Ancienne · Tome 2' }))
    await userEvent.click(await screen.findByRole('menuitem', { name: 'Voir la série' }))
    expect(router.state.location.pathname).toBe('/series/7')
  })

  it('redemande « Continuer la lecture » à chaque affichage : une série lue ailleurs en disparaît', async () => {
    let items = reading
    mockApi({ ...api(), '/api/continue': () => json(items) })
    // Délai de la production (30 s) : sans `staleTime: 0` sur cette liste, l'accueil la garderait.
    const { router } = renderAt('/', { staleTime: 30_000 })
    expect(await screen.findByRole('region', { name: 'Continuer la lecture' })).toBeInTheDocument()
    // Marquée lue sur un autre appareil, puis retour à l'accueil quelques secondes après.
    items = []
    await act(() => router.navigate('/series'))
    expect(await screen.findByRole('heading', { level: 1, name: 'Séries' })).toBeInTheDocument()
    await act(() => router.navigate('/'))
    await waitFor(() => expect(screen.queryByRole('region', { name: 'Continuer la lecture' })).toBeNull())
  })

  it('montre les derniers ajouts de chaque bibliothèque et mène à la grille', async () => {
    mockApi(api([]))
    const { router } = renderAt('/')
    const shelf = within(await screen.findByRole('region', { name: 'Mangas' }))
    const titles = shelf.getAllByRole('listitem').map((li) => within(li).getAllByTitle(/./)[0].textContent)
    expect(titles).toEqual(['Récente', 'Ancienne'])
    expect(screen.queryByRole('region', { name: 'Continuer la lecture' })).toBeNull()
    expect(within(screen.getByRole('region', { name: 'Vide' })).getByText(/Aucune série/)).toBeInTheDocument()
    await userEvent.click(shelf.getByRole('link', { name: 'Tout voir : Mangas' }))
    expect(router.state.location.pathname).toBe('/libraries/1')
  })

  it('remplace une couverture qui ne se charge pas par la couverture générée', async () => {
    mockApi(api([]))
    renderAt('/')
    const card = await within(await screen.findByRole('region', { name: 'Mangas' })).findByRole('link', { name: /Récente/ })
    const img = card.querySelector('img') as HTMLImageElement
    expect(img).toHaveAttribute('srcset', expect.stringContaining('/api/pages/c8/image?w=480&f=jpeg 480w'))
    expect(img).toHaveAttribute('loading', 'lazy')
    fireEvent.error(img)
    expect(within(card).getByTestId('fallback-cover')).toHaveTextContent('Récente')
  })

  it('montre les nouveautés des séries suivies après « Continuer la lecture », jusqu’à « Tout marquer comme vu »', async () => {
    const added: NewVolume[] = [{ series_id: 8, series_name: 'Récente', library_id: 1, added_at: '2026-11-26T09:00:00.000Z', volume: { ...volume, volume_id: 'v4', number: 4 } }]
    let items = added
    const fetch = mockApi({
      ...api(),
      '/api/me/new': () => json(items),
      '/api/me/new/seen': () => {
        items = []
        return new Response(null, { status: 204 })
      },
    })
    renderAt('/')
    const section = await screen.findByRole('region', { name: 'Nouveautés' })
    const regions = screen.getAllByRole('region')
    expect(regions[0]).toHaveAccessibleName('Continuer la lecture')
    expect(regions[1]).toBe(section)
    const card = within(section).getByRole('link', { name: /Récente/ })
    expect(card).toHaveAttribute('href', '/read/v4')
    expect(card).toHaveTextContent('Tome 4')
    expect(card).toHaveTextContent('Nouveau')
    await userEvent.click(within(section).getByRole('button', { name: 'Actions pour Récente · Tome 4' }))
    expect(await screen.findByRole('menuitem', { name: 'Voir la série' })).toHaveAttribute('href', '/series/8')
    await userEvent.keyboard('{Escape}')
    await userEvent.click(within(section).getByRole('button', { name: 'Tout marquer comme vu' }))
    await waitFor(() => expect(screen.queryByRole('region', { name: 'Nouveautés' })).toBeNull())
    expect(fetch.mock.calls.some(([url, init]) => url === '/api/me/new/seen' && init?.method === 'POST')).toBe(true)
  })

  it('montre « À lire » dans l’ordre d’ajout, après les nouveautés', async () => {
    const marked = [
      { ...series[0], to_read_at: '2026-11-20T00:00:00.000Z' },
      { ...series[1], to_read_at: '2026-11-10T00:00:00.000Z' },
    ]
    mockApi({ ...api(), '/api/series': () => json(marked) })
    renderAt('/')
    const section = within(await screen.findByRole('region', { name: 'À lire' }))
    expect(section.getAllByRole('link', { name: /Récente|Ancienne/ }).map((l) => l.getAttribute('href'))).toEqual(['/series/8', '/series/7'])
    expect(screen.getAllByRole('region')[1]).toHaveAccessibleName('À lire')
  })

  it('sans nouveauté, pas de section', async () => {
    mockApi(api())
    renderAt('/')
    await screen.findByRole('region', { name: 'Continuer la lecture' })
    expect(screen.queryByRole('region', { name: 'Nouveautés' })).toBeNull()
    expect(screen.queryByRole('region', { name: 'À lire' })).toBeNull()
  })

  it('explique quoi faire sans bibliothèque', async () => {
    mockApi({ '/api/libraries': () => json([]), '/api/series': () => json([]), '/api/continue': () => json([]) })
    renderAt('/')
    expect(await screen.findByText("Aucune bibliothèque pour l'instant.")).toBeInTheDocument()
  })

  it('affiche une erreur et réessaie, avec des couvertures vides pendant le nouvel essai', async () => {
    let calls = 0
    let release = () => {}
    mockApi({
      ...api([]),
      '/api/libraries': () =>
        ++calls === 1
          ? json({ code: 'internal', message: 'erreur interne' }, 500)
          : new Promise<Response>((resolve) => (release = () => resolve(json(libraries)))),
    })
    renderAt('/')
    const main = within(screen.getByRole('main'))
    expect(await main.findByRole('alert')).toHaveTextContent('Erreur interne du serveur')
    await userEvent.click(main.getByRole('button', { name: 'Réessayer' }))
    expect(await main.findByText('Chargement…')).toBeInTheDocument()
    release()
    expect(await screen.findByRole('region', { name: 'Mangas' })).toBeInTheDocument()
  })
})

describe('couverture générée', () => {
  it('garde la même teinte pour un titre, et en change pour un autre', () => {
    expect(titleHue('One Piece')).toBe(titleHue('One Piece'))
    expect(titleHue('One Piece')).not.toBe(titleHue('Toriko'))
    expect(titleHue('')).toBe(0)
  })
})
