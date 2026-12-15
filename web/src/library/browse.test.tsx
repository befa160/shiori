import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, describe, expect, it, vi } from 'vitest'
import type { Library, SeriesSummary } from '@/api/types'
import { json, mockApi, renderAt } from '@/test/render'

afterEach(() => vi.unstubAllGlobals())

const libraries: Library[] = [
  { id: 1, name: 'Mangas', root: '/m', kind: 'manga', watch: true, series_count: 2, volume_count: 2 },
  { id: 2, name: 'Comics', root: '/c', kind: 'comics', watch: true, series_count: 1, volume_count: 1 },
]
const base = {
  library_id: 1,
  volume_count: 1,
  read_count: 0,
  page_count: 30,
  pages_read: 0,
  reading_status: 'unread',
  publication_status: null,
  created_at: '2026-01-01T00:00:00.000Z',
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
  { ...base, id: 1, name: 'Akira', reading_status: 'read', read_count: 1, publication_status: 'completed' },
  { ...base, id: 2, name: 'Été en pente', created_at: '2026-11-01T00:00:00.000Z' },
  { ...base, id: 3, name: 'Watchmen', library_id: 2, publication_status: 'completed' },
]

const serve = (libs = libraries) => mockApi({ '/api/libraries': () => json(libs), '/api/series': () => json(series) })
// Cartes de séries seulement (les puces de tags choisis sont aussi des éléments de liste).
const grid = () =>
  within(screen.getByRole('main'))
    .getAllByRole('listitem')
    .flatMap((li) => within(li).queryAllByTitle(/./).slice(0, 1))
    .map((title) => title.textContent)
const search = () => screen.getByRole('searchbox', { name: 'Rechercher une série' })

describe('séries : recherche, filtres et tri', () => {
  it('cherche à la frappe, sans accents, et garde la recherche dans l’adresse', async () => {
    serve()
    const { router } = renderAt('/series')
    expect(await screen.findByRole('heading', { level: 1, name: 'Séries' })).toBeInTheDocument()
    expect(await screen.findByText('3 séries')).toHaveAttribute('aria-live', 'polite')
    await userEvent.type(search(), 'ete')
    expect(grid()).toEqual(['Été en pente'])
    expect(screen.getByText('1 série')).toBeInTheDocument()
    expect(router.state.location.search).toBe('?q=ete')
    // Taper ne remplit pas l'historique.
    expect(router.state.historyAction).toBe('REPLACE')
  })

  it('filtre par tags : liste cherchable, tous exigés, puces à retirer, lien direct', async () => {
    mockApi({
      '/api/libraries': () => json(libraries),
      '/api/series': () =>
        json([
          { ...series[0], tags: ['SF', 'Action'] },
          { ...series[1], tags: ['Comédie', 'sf'] },
          series[2],
        ]),
    })
    const { router } = renderAt('/series')
    await userEvent.click(await screen.findByRole('button', { name: 'Tags' }))
    const list = () => within(screen.getByRole('list', { name: 'Tags' }))
    expect(list().getAllByRole('checkbox').map((c) => c.closest('label')?.textContent)).toEqual([
      'Action1 série',
      'Comédie1 série',
      'SF2 séries',
    ])
    // Le tag se cherche aussi par son mot de source, en anglais.
    await userEvent.type(screen.getByRole('searchbox', { name: 'Chercher un tag' }), 'comedy')
    expect(list().getAllByRole('checkbox')).toHaveLength(1)
    await userEvent.clear(screen.getByRole('searchbox', { name: 'Chercher un tag' }))
    await userEvent.type(screen.getByRole('searchbox', { name: 'Chercher un tag' }), 'come')
    expect(list().getAllByRole('checkbox')).toHaveLength(1)
    await userEvent.click(list().getByRole('checkbox', { name: /Comédie/ }))
    expect(router.state.location.search).toBe('?tag=Comedy')
    expect(grid()).toEqual(['Été en pente'])
    await userEvent.clear(screen.getByRole('searchbox', { name: 'Chercher un tag' }))
    await userEvent.type(screen.getByRole('searchbox', { name: 'Chercher un tag' }), 'zzz')
    expect(screen.getByText('Aucun tag ne correspond.')).toBeInTheDocument()
    await userEvent.keyboard('{Escape}')

    // Un lien de fiche série (`?tag=sf`) : casse et accents ignorés.
    await router.navigate('/series?tag=sf&tag=action')
    expect(await screen.findByRole('button', { name: '2 tags' })).toBeInTheDocument()
    expect(grid()).toEqual(['Akira'])
    // Puces à la graphie des séries.
    expect(screen.getByRole('button', { name: 'Retirer le tag SF' })).toHaveTextContent('SF')
    await userEvent.click(screen.getByRole('button', { name: 'Retirer le tag Action' }))
    expect(grid()).toEqual(['Akira', 'Été en pente'])
    // Décocher dans la liste retire le tag aussi.
    await userEvent.click(screen.getByRole('button', { name: '1 tag' }))
    await userEvent.click(within(screen.getByRole('list', { name: 'Tags' })).getByRole('checkbox', { name: /SF/ }))
    expect(router.state.location.search).toBe('')
    expect(grid()).toEqual(['Akira', 'Été en pente', 'Watchmen'])
  })

  it('marque une série depuis le menu de sa carte', async () => {
    const fetch = mockApi({
      '/api/libraries': () => json(libraries),
      '/api/series': () => json([series[0]]),
      '/api/series/1/read': () => json({}),
    })
    renderAt('/series')
    // Lue : seulement « non lu », après confirmation.
    await userEvent.click(await screen.findByRole('button', { name: 'Actions pour Akira' }))
    expect(screen.queryByRole('menuitem', { name: 'Marquer comme lu' })).toBeNull()
    await userEvent.click(await screen.findByRole('menuitem', { name: 'Marquer comme non lu' }))
    await userEvent.click(within(await screen.findByRole('alertdialog')).getByRole('button', { name: 'Marquer comme non lu' }))
    await waitFor(() => expect(fetch.mock.calls.some(([url, init]) => url === '/api/series/1/read' && init?.method === 'DELETE')).toBe(true))
  })

  it('montre la couverture d’une source quand elle a été choisie', async () => {
    mockApi({
      '/api/libraries': () => json(libraries),
      '/api/series': () => json([{ ...series[0], cover_page_id: 'p1', cover_image_id: 'c1' }]),
    })
    renderAt('/series')
    const akira = (await screen.findByRole('link', { name: /^Akira/ })).closest('[role=listitem]') as HTMLElement
    const img = akira.querySelector('img') as HTMLImageElement
    expect(img.getAttribute('src')).toBe('/api/covers/c1?w=320&f=jpeg')
    expect(img.getAttribute('srcset')).toContain('/api/covers/c1?w=160&f=jpeg 160w')
  })

  it('montre l’auteur sous le titre, et sur la couverture de repli', async () => {
    mockApi({
      '/api/libraries': () => json(libraries),
      '/api/series': () => json([{ ...series[0], authors: ['Katsuhiro Ōtomo', 'Autre'] }, series[1]]),
    })
    renderAt('/series')
    const akira = (await screen.findByRole('link', { name: /^Akira/ })).closest('[role=listitem]') as HTMLElement
    expect(within(akira).getByText('Katsuhiro Ōtomo, Autre', { selector: 'p' })).toBeInTheDocument()
    expect(within(within(akira).getByTestId('fallback-cover')).getByText('Katsuhiro Ōtomo, Autre')).toBeInTheDocument()
    // Sans auteur, le nombre de tomes.
    const ete = screen.getByRole('link', { name: /^Été en pente/ }).closest('[role=listitem]') as HTMLElement
    expect(within(ete).getByText('1 tome')).toBeInTheDocument()
  })

  it('filtre et trie depuis les listes, et efface les filtres en gardant le tri', async () => {
    serve()
    const { router } = renderAt('/series')
    await screen.findByText('3 séries')
    await userEvent.click(screen.getByRole('combobox', { name: 'Publication' }))
    await userEvent.click(await screen.findByRole('option', { name: 'Publication terminée' }))
    expect(grid()).toEqual(['Akira', 'Watchmen'])
    expect(screen.getByRole('combobox', { name: 'Publication' })).toHaveClass('text-primary')
    await userEvent.click(screen.getByRole('combobox', { name: 'Bibliothèque' }))
    await userEvent.click(await screen.findByRole('option', { name: 'Comics' }))
    expect(grid()).toEqual(['Watchmen'])
    await userEvent.click(screen.getByRole('combobox', { name: 'Tri' }))
    await userEvent.click(await screen.findByRole('option', { name: 'Récemment ajoutées' }))
    expect(new URLSearchParams(router.state.location.search).get('sort')).toBe('added')

    await userEvent.click(screen.getByRole('button', { name: 'Effacer les filtres' }))
    expect(router.state.location.search).toBe('?sort=added')
    expect(grid()).toEqual(['Été en pente', 'Akira', 'Watchmen'])
    expect(screen.queryByRole('button', { name: 'Effacer les filtres' })).toBeNull()
  })

  it('applique les filtres d’un lien, et propose de les effacer quand rien ne correspond', async () => {
    serve()
    const { router } = renderAt('/series?read=read&q=watch')
    expect(await screen.findByText('Aucune série ne correspond.')).toBeInTheDocument()
    expect(screen.getByText('0 série')).toBeInTheDocument()
    expect(search()).toHaveValue('watch')
    expect(screen.getByRole('combobox', { name: 'Lecture' })).toHaveTextContent('Lues')
    await userEvent.click(within(screen.getByRole('main')).getAllByRole('button', { name: 'Effacer les filtres' })[1])
    expect(router.state.location.search).toBe('')
    expect(grid()).toHaveLength(3)
    expect(search()).toHaveValue('')
  })

  it('ne propose pas de choisir la bibliothèque quand il n’y en a qu’une', async () => {
    serve([libraries[0]])
    renderAt('/series')
    await screen.findByText('3 séries')
    expect(screen.queryByRole('combobox', { name: 'Bibliothèque' })).toBeNull()
  })

  it('l’onglet Recherche ouvre le même écran, champ prêt à taper', async () => {
    serve()
    const { router } = renderAt('/')
    const tabs = screen.getAllByRole('navigation', { name: 'Navigation principale' })[1]
    await userEvent.click(within(tabs).getByRole('link', { name: 'Recherche' }))
    expect(router.state.location.pathname).toBe('/search')
    expect(await screen.findByRole('heading', { level: 1, name: 'Recherche' })).toBeInTheDocument()
    expect(search()).toHaveFocus()
    expect(within(tabs).getByRole('link', { name: 'Recherche' })).toHaveAttribute('aria-current', 'page')
    expect(within(tabs).getByRole('link', { name: 'Séries' })).not.toHaveAttribute('aria-current')
  })
})
