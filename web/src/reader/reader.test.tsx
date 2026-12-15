import { act, fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import type { PageInfo, SeriesDetail, VolumeDetail } from '@/api/types'
import { json, mockApi, renderAt, NO_METADATA, NO_VOLUME_METADATA, READER } from '@/test/render'

// Le lecteur est une route `lazy` : chargé à froid (transformé, instrumenté pour la couverture),
// il dépassait parfois le délai d'attente du premier test sur une machine chargée.
beforeAll(() => import('@/reader/Reader'))

const VOLUME = 'a'.repeat(64)
type Mode = 'rtl' | 'ltr' | 'vertical'
type Layout = 'single' | 'double' | 'auto'
// Page simple par défaut : jsdom simule un écran paysage, où `auto` passerait en double.
type Turn = 'reading' | 'ltr' | 'rtl'
const settings = (reading_mode: Mode, page_layout: Layout = 'single', page_turn: Turn = 'reading') =>
  ({ reading_mode, page_layout, page_turn, reading_mode_override: null, page_layout_override: null, page_turn_override: null }) as const
const page = (n: number, status: 'ok' | 'broken' = 'ok', wide = false): PageInfo => ({
  id: `p${n}`,
  ordinal: n - 1,
  width: wide ? 2400 : 1200,
  height: 1800,
  media_type: 'image/jpeg',
  status,
})
const volume = (mode: Mode = 'rtl', layout: Layout = 'single'): VolumeDetail => ({
  id: VOLUME,
  size: 1,
  format: 'cbz',
  status: 'ok',
  page_count: 3,
  scanned_at: '',
  locations: [{ path: '/m/Toriko/Toriko T16.cbz', library_id: 1, series_id: 7 }],
  issues: [],
  settings: settings(mode, layout),
  progress: null,
  ...NO_VOLUME_METADATA,
})
const series: SeriesDetail = {
  id: 7,
  library_id: 1,
  name: 'Toriko',
  folder: 'Toriko',
  publication_status: null,
  metadata: NO_METADATA,
  locked: [],
  sources: [],
  followed: false,
  to_read: false,
  collections: [],
  resume_volume_id: null,
  missing_volumes: null,
  page_count: 3,
  pages_read: 0,
  settings: settings('rtl'),
  volumes: [
    { volume_id: VOLUME, kind: 'volume', number: 16, number_end: null, status: 'ok', page_count: 3, cover_page_id: null, file_name: 'Toriko T16.cbz' },
  ],
}

function api(mode: Mode = 'rtl', pages = [page(1), page(2, 'broken'), page(3)], layout: Layout = 'single') {
  return mockApi({
    [`/api/volumes/${VOLUME}`]: () => json(volume(mode, layout)),
    [`/api/volumes/${VOLUME}/pages`]: () => json(pages),
    '/api/series/7': () => json(series),
  })
}

const img = () => screen.getByRole('img', { name: /^Page \d sur 3$/ })

/** Tab montre les commandes et met le focus sur « Retour » à l'image suivante : on l'attend, sinon
 * un clic juste après (machine lente) ouvrirait un panneau que ce focus tardif refermerait. */
async function showControls() {
  await userEvent.keyboard('{Tab}')
  await waitFor(() => expect(screen.getByRole('link', { name: 'Retour' })).toHaveFocus())
}
const main = () => screen.getByRole('main')

beforeEach(() => {
  // jsdom ne mesure rien : écran de 900 px de large pour les zones de tap.
  vi.spyOn(HTMLElement.prototype, 'clientWidth', 'get').mockReturnValue(900)
})
afterEach(() => {
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
})

describe('lecteur', () => {
  it('reste sombre, quel que soit le thème de l’interface', async () => {
    document.documentElement.dataset.theme = 'light'
    api('rtl')
    renderAt(`/read/${VOLUME}`)
    // Premier test du fichier : le lecteur (route `lazy`) peut encore se charger à froid.
    await screen.findByRole('img', { name: 'Page 1 sur 3' }, { timeout: 5000 })
    expect(document.documentElement.dataset.theme).toBe('dark')
    expect(document.documentElement).toHaveClass('dark')
  })

  it('affiche la page 1 à la taille de l’écran, puis avance au clavier dans le sens manga', async () => {
    api('rtl')
    const { router } = renderAt(`/read/${VOLUME}`)
    // jsdom : écran 1024×768, page 1200×1800 → 512 px affichés → largeur fixe 640 (< 1200).
    expect(await screen.findByRole('img', { name: 'Page 1 sur 3' })).toHaveAttribute('src', '/api/pages/p1/image?w=640&f=avif')
    // Le titre suit, une fois la série chargée (elle dépend du tome).
    await waitFor(() => expect(document.title).toBe('Toriko · Tome 16 · Shiori'))
    await userEvent.keyboard('{ArrowRight}')
    expect(img()).toHaveAccessibleName('Page 1 sur 3') // en manga, la flèche droite recule
    await userEvent.keyboard('{ArrowLeft}')
    // Page 2 cassée : une erreur explicite à sa place, jamais une autre image.
    const broken = screen.getByRole('img', { name: /^Page 2 sur 3 :/ })
    expect(broken).toHaveTextContent("Page illisible dans l'archive")
    expect(router.state.location.search).toBe('?page=p2')
    await userEvent.keyboard('{End}')
    expect(img()).toHaveAccessibleName('Page 3 sur 3')
    expect(screen.getByText('Page 3 sur 3', { selector: '[aria-live]' })).toBeInTheDocument()
  })

  it('tourne les pages au tap selon le sens de lecture et affiche les commandes au centre', async () => {
    api('ltr')
    renderAt(`/read/${VOLUME}`)
    await screen.findByRole('img', { name: 'Page 1 sur 3' })
    const tap = (x: number) => {
      fireEvent.pointerDown(main(), { clientX: x, clientY: 300 })
      fireEvent.pointerUp(main(), { clientX: x, clientY: 300 })
    }
    tap(850)
    expect(screen.getByRole('img', { name: /^Page 2 sur 3/ })).toBeInTheDocument()
    tap(50)
    expect(img()).toHaveAccessibleName('Page 1 sur 3')
    const toolbar = screen.getByRole('toolbar', { hidden: true })
    expect(toolbar).toHaveClass('invisible')
    tap(450)
    // Au doigt, le tap au centre montre les commandes tout de suite (plus de double tap à attendre).
    expect(toolbar).not.toHaveClass('invisible')
    expect(within(toolbar).getByRole('link', { name: 'Retour' })).toHaveAttribute('href', '/series/7')
    await userEvent.click(within(toolbar).getByRole('button', { name: 'Page suivante' }))
    expect(screen.getByRole('img', { name: /^Page 2 sur 3/ })).toBeInTheDocument()
    await userEvent.keyboard('{Escape}')
    expect(toolbar).toHaveClass('invisible')
    await userEvent.keyboard('{Escape}')
    expect(toolbar).toHaveClass('invisible') // Échap ne fait que masquer
    // Au clavier, Tab montre les commandes et y place le focus.
    await userEvent.keyboard('{Tab}')
    expect(toolbar).not.toHaveClass('invisible')
    await waitFor(() => expect(within(toolbar).getByRole('link', { name: 'Retour' })).toHaveFocus())
  })

  it('tourne les pages au balayage, sauf depuis le bord de l’écran', async () => {
    api('rtl')
    renderAt(`/read/${VOLUME}`)
    await screen.findByRole('img', { name: 'Page 1 sur 3' })
    const swipe = (from: number, to: number) => {
      fireEvent.pointerDown(main(), { clientX: from, clientY: 300 })
      fireEvent.pointerUp(main(), { clientX: to, clientY: 300 })
    }
    swipe(10, 300) // part du bord : geste système
    expect(img()).toHaveAccessibleName('Page 1 sur 3')
    swipe(300, 300 + 120 * -1) // vers la gauche en manga : recule (déjà au début)
    swipe(300, 420) // vers la droite en manga : avance
    expect(screen.getByRole('img', { name: /^Page 2 sur 3/ })).toBeInTheDocument()
  })

  it('ne tourne jamais la page pendant un pincement à deux doigts, ni au clic droit', async () => {
    api('ltr')
    renderAt(`/read/${VOLUME}`)
    await screen.findByRole('img', { name: 'Page 1 sur 3' })
    const touch = { pointerType: 'touch' }
    fireEvent.pointerDown(main(), { ...touch, pointerId: 1, clientX: 300, clientY: 300 })
    fireEvent.pointerDown(main(), { ...touch, pointerId: 2, clientX: 600, clientY: 300 })
    fireEvent.pointerUp(main(), { ...touch, pointerId: 2, clientX: 750, clientY: 300 })
    fireEvent.pointerUp(main(), { ...touch, pointerId: 1, clientX: 150, clientY: 300 })
    expect(img()).toHaveAccessibleName('Page 1 sur 3')
    // Après le pincement, un tap redevient un tap.
    fireEvent.pointerDown(main(), { ...touch, pointerId: 3, clientX: 850, clientY: 300 })
    fireEvent.pointerUp(main(), { ...touch, pointerId: 3, clientX: 850, clientY: 300 })
    expect(screen.getByRole('img', { name: /^Page 2 sur 3/ })).toBeInTheDocument()
    // Clic droit sur le côté « page précédente » : rien.
    const mouse = { pointerType: 'mouse', button: 2, pointerId: 4 }
    fireEvent.pointerDown(main(), { ...mouse, clientX: 50, clientY: 300 })
    fireEvent.pointerUp(main(), { ...mouse, clientX: 50, clientY: 300 })
    expect(screen.getByRole('img', { name: /^Page 2 sur 3/ })).toBeInTheDocument()
    // Un geste interrompu par le système ne laisse rien en suspens.
    fireEvent.pointerDown(main(), { ...touch, pointerId: 5, clientX: 850, clientY: 300 })
    fireEvent.pointerCancel(main(), { ...touch, pointerId: 5 })
    fireEvent.pointerUp(main(), { ...touch, pointerId: 5, clientX: 850, clientY: 300 })
    expect(screen.getByRole('img', { name: /^Page 2 sur 3/ })).toBeInTheDocument()
  })

  it('au clavier dans les commandes, les touches vont au bouton ou au curseur qui a le focus', async () => {
    api('ltr')
    const { router } = renderAt(`/read/${VOLUME}`)
    await screen.findByRole('img', { name: 'Page 1 sur 3' })
    await userEvent.keyboard('{Tab}')
    const back = screen.getByRole('link', { name: 'Retour' })
    await waitFor(() => expect(back).toHaveFocus())
    // Espace sur « Retour » ne tourne pas la page.
    await userEvent.keyboard(' ')
    expect(router.state.location.search).toBe('')
    // Le curseur : chaque appui de flèche change la page (validation immédiate au clavier).
    const slider = screen.getByRole('slider', { name: 'Page' })
    slider.focus()
    await userEvent.keyboard('{ArrowRight}')
    expect(router.state.location.search).toBe('?page=p2')
    expect(screen.getByText('2 / 3')).toBeInTheDocument()
  })

  it('reprend la page donnée dans l’adresse', async () => {
    api('ltr')
    renderAt(`/read/${VOLUME}?page=p3`)
    expect(await screen.findByRole('img', { name: 'Page 3 sur 3' })).toBeInTheDocument()
    await userEvent.keyboard('{ArrowLeft}') // gauche à droite : la flèche gauche recule
    expect(screen.getByRole('img', { name: /^Page 2 sur 3/ })).toBeInTheDocument()
  })

  it('retente en originale si le rendu échoue, puis montre la cause donnée par le serveur', async () => {
    const fetch = api('ltr')
    renderAt(`/read/${VOLUME}`)
    const first = await screen.findByRole('img', { name: 'Page 1 sur 3' })
    fireEvent.error(first)
    expect(img()).toHaveAttribute('src', '/api/pages/p1/image')
    fetch.mockImplementation(async () => json({ code: 'volume_changed', message: 'le fichier a changé' }, 409))
    await act(async () => fireEvent.error(img()))
    expect(await screen.findByRole('img', { name: /^Page 1 sur 3 :/ })).toHaveTextContent(
      'Le fichier a changé depuis le scan : à rescanner',
    )
  })

  it('précharge les pages voisines', async () => {
    const loaded: string[] = []
    vi.stubGlobal(
      'Image',
      class {
        set src(url: string) {
          loaded.push(url)
        }
      },
    )
    api('ltr')
    renderAt(`/read/${VOLUME}`)
    await screen.findByRole('img', { name: 'Page 1 sur 3' })
    // La page 2 est cassée : rien à précharger pour elle.
    expect(loaded).toEqual(['/api/pages/p3/image?w=640&f=avif'])
  })

  it('parle la langue enregistrée, même hors du cadre commun', async () => {
    api('ltr')
    mockApi({
      '/api/settings': () => json({ language: 'en' }),
      [`/api/volumes/${VOLUME}`]: () => json(volume('ltr')),
      [`/api/volumes/${VOLUME}/pages`]: () => json([page(1)]),
      '/api/series/7': () => json(series),
    })
    renderAt(`/read/${VOLUME}`)
    expect(await screen.findByRole('img', { name: 'Page 1 of 1' })).toBeInTheDocument()
  })
})

describe('double page', () => {
  const book = [page(1), page(2), page(3), page(4, 'ok', true), page(5), page(6)]
  const shown = () => screen.getAllByRole('img').map((i) => i.getAttribute('alt'))

  it('en paysage, auto montre deux pages : couverture seule, double page seule, paires dans le sens manga', async () => {
    api('rtl', book, 'auto')
    renderAt(`/read/${VOLUME}`)
    expect(await screen.findByRole('img', { name: 'Page 1 sur 6' })).toBeInTheDocument()
    await userEvent.keyboard('{ArrowLeft}')
    // Pages 2 et 3 côte à côte : en manga, la 2 est à droite (rangée inversée).
    expect(shown()).toEqual(['Page 2 sur 6', 'Page 3 sur 6'])
    expect(screen.getByRole('img', { name: 'Page 2 sur 6' }).parentElement).toHaveClass('flex-row-reverse')
    expect(screen.getByText('Pages 2 et 3 sur 6', { selector: '[aria-live]' })).toBeInTheDocument()
    expect(screen.getByText('2–3 / 6')).toBeInTheDocument()
    // Chaque page reçoit la moitié de l'écran : 1024×768, page 1200×1800 → 512 px → 640.
    expect(screen.getByRole('img', { name: 'Page 2 sur 6' })).toHaveAttribute('src', '/api/pages/p2/image?w=640&f=avif')
    await userEvent.keyboard('{ArrowLeft}')
    expect(shown()).toEqual(['Page 4 sur 6'])
    await userEvent.keyboard('{ArrowLeft}')
    expect(shown()).toEqual(['Page 5 sur 6', 'Page 6 sur 6'])
  })

  it('le panneau Affichage change la disposition, décale les paires et coupe les doubles pages', async () => {
    api('ltr', book, 'double')
    renderAt(`/read/${VOLUME}?page=p2`)
    expect(await screen.findByRole('img', { name: 'Page 2 sur 6' })).toBeInTheDocument()
    expect(shown()).toEqual(['Page 2 sur 6', 'Page 3 sur 6'])
    await showControls()
    await userEvent.click(screen.getByRole('button', { name: 'Affichage' }))
    await userEvent.click(await screen.findByRole('button', { name: "Décaler d'une page" }))
    // Décalé : la page 2 est seule, la 3 démarre la paire suivante.
    expect(shown()).toEqual(['Page 2 sur 6'])
    // En simple, la double page est coupée en deux moitiés successives (gauche d'abord en BD).
    await userEvent.click(screen.getByRole('radio', { name: 'Simple' }))
    // Échap ferme d'abord le panneau, puis masque les commandes : les touches reviennent aux pages.
    await userEvent.keyboard('{Escape}')
    expect(screen.queryByRole('radio', { name: 'Simple' })).toBeNull()
    expect(screen.getByRole('toolbar', { hidden: true })).not.toHaveClass('invisible')
    await userEvent.keyboard('{Escape}')
    expect(screen.getByRole('toolbar', { hidden: true })).toHaveClass('invisible')
    await userEvent.keyboard('{End}')
    expect(shown()).toEqual(['Page 6 sur 6'])
    await userEvent.keyboard('{ArrowLeft}{ArrowLeft}')
    expect(shown()).toEqual(['Page 4 sur 6 (moitié droite)'])
    await userEvent.keyboard('{ArrowLeft}')
    expect(shown()).toEqual(['Page 4 sur 6 (moitié gauche)'])
    // L'annonce aux lecteurs d'écran dit aussi de quelle moitié il s'agit.
    expect(screen.getByText('Page 4 sur 6 (moitié gauche)', { selector: '[aria-live]' })).toBeInTheDocument()
    // Et on repart en avant à travers les deux moitiés, sans rester bloqué sur la première.
    await userEvent.keyboard('{ArrowRight}')
    expect(shown()).toEqual(['Page 4 sur 6 (moitié droite)'])
    await userEvent.keyboard('{ArrowRight}')
    expect(shown()).toEqual(['Page 5 sur 6'])
    await userEvent.keyboard('{ArrowLeft}{ArrowLeft}')
    // L'image entière, deux fois la largeur de la boîte, demandée pour deux écrans de large.
    const halfImage = screen.getByRole('img', { name: 'Page 4 sur 6 (moitié gauche)' })
    expect(halfImage).toHaveStyle({ width: '200%' })
    // Doubles pages entières : une seule vue.
    await showControls()
    await userEvent.click(screen.getByRole('button', { name: 'Affichage' }))
    await userEvent.click(await screen.findByRole('radio', { name: 'Entières' }))
    expect(shown()).toEqual(['Page 4 sur 6'])
  })
})

describe('panneau Affichage ouvert', () => {
  it('toucher la page pour le fermer ne la tourne pas', async () => {
    api('ltr', [page(1), page(2), page(3)], 'single')
    renderAt(`/read/${VOLUME}`)
    await screen.findByRole('img', { name: 'Page 1 sur 3' })
    await showControls()
    await userEvent.click(screen.getByRole('button', { name: 'Affichage' }))
    await screen.findByRole('radio', { name: 'Simple' })
    // Côté « page suivante » : le toucher ferme seulement le panneau (Radix, à son rythme).
    fireEvent.pointerDown(main(), { pointerType: 'touch', pointerId: 9, clientX: 850, clientY: 300 })
    fireEvent.pointerUp(main(), { pointerType: 'touch', pointerId: 9, clientX: 850, clientY: 300 })
    expect(img()).toHaveAccessibleName('Page 1 sur 3')
  })

  it('la luminosité assombrit les pages, pas les commandes, et reste sur l’appareil', async () => {
    localStorage.setItem('shiori.brightness', '20')
    api('ltr', [page(1), page(2), page(3)], 'single')
    renderAt(`/read/${VOLUME}`)
    await screen.findByRole('img', { name: 'Page 1 sur 3' })
    const veil = () => document.querySelector<HTMLElement>('[data-reader] > [aria-hidden].bg-black')
    // Valeur gardée sous le minimum : ramenée à 30 %.
    expect(veil()?.style.opacity).toBe('0.7')
    expect(veil()).toHaveClass('pointer-events-none', 'z-10')
    expect(screen.getByRole('toolbar', { hidden: true })).toHaveClass('z-20')
    await showControls()
    await userEvent.click(screen.getByRole('button', { name: 'Affichage' }))
    const slider = await screen.findByRole('slider', { name: 'Luminosité' })
    expect(slider).toHaveAttribute('aria-valuetext', expect.stringMatching(/^30\s%$/))
    fireEvent.keyDown(slider, { key: 'End' })
    expect(slider).toHaveAttribute('aria-valuetext', expect.stringMatching(/^100\s%$/))
    expect(veil()).toBeNull()
    fireEvent.keyDown(slider, { key: 'ArrowLeft' })
    expect(veil()?.style.opacity).toBe('0.05')
    expect(localStorage.getItem('shiori.brightness')).toBe('95')
  })
})

describe('progression, réglages de la série, tome suivant', () => {
  const NEXT = 'c'.repeat(64)
  const progress = (ordinal: number) => ({ page_id: `p${ordinal + 1}`, ordinal, page_count: 3, finished: ordinal === 2, updated_at: '' })
  const twoVolumes: SeriesDetail = {
    ...series,
    volumes: [...series.volumes, { ...series.volumes[0], volume_id: NEXT, number: 17, file_name: 'Toriko T17.cbz' }],
  }
  function serve(over: Partial<VolumeDetail> = {}, extra: Record<string, () => Response | Promise<Response>> = {}) {
    return mockApi({
      [`/api/volumes/${VOLUME}`]: () => json({ ...volume('ltr'), ...over }),
      [`/api/volumes/${VOLUME}/pages`]: () => json([page(1), page(2, 'broken'), page(3)]),
      '/api/series/7': () => json(twoVolumes),
      ...extra,
    })
  }
  /** Corps des requêtes envoyées avec cette méthode. */
  const sent = (fetch: ReturnType<typeof mockApi>, method: string) =>
    fetch.mock.calls
      .filter(([, init]) => init?.method === method)
      .map(([url, init]) => [url, JSON.parse(init?.body as string)])
      // Le fuseau de l'appareil part avec chaque page (statistiques) : vérifié à part.
      .map(([url, body]) => {
        delete body.utc_offset
        return [url, body]
      })

  it('reprend à la dernière page lue ; un tome terminé repart du début', async () => {
    serve({ progress: progress(1) })
    const { unmount } = renderAt(`/read/${VOLUME}`)
    expect(await screen.findByRole('img', { name: /^Page 2 sur 3/ })).toBeInTheDocument()
    unmount()
    serve({ progress: progress(2) })
    renderAt(`/read/${VOLUME}`)
    expect(await screen.findByRole('img', { name: 'Page 1 sur 3' })).toBeInTheDocument()
  })

  it("redemande l'accueil au retour : « Continuer la lecture » et les séries suivent la lecture", async () => {
    const fetch = serve({}, {
      [`/api/volumes/${VOLUME}/progress`]: () => json(progress(1)),
      '/api/libraries': () => json([]),
      '/api/series': () => json([]),
      '/api/continue': () => json([]),
    })
    const calls = (url: string) => fetch.mock.calls.filter(([u, init]) => u === url && !init?.method).length
    // Données gardées 30 s comme en production : seule la péremption après l'enregistrement
    // les fait redemander.
    const { router } = renderAt('/', { staleTime: 30_000 })
    await waitFor(() => expect(calls('/api/continue')).toBe(1))
    await act(() => router.navigate(`/read/${VOLUME}`))
    await screen.findByRole('img', { name: 'Page 1 sur 3' })
    await userEvent.keyboard('{ArrowRight}')
    await waitFor(() => expect(sent(fetch, 'PUT')).toHaveLength(1), { timeout: 2000 })
    await act(() => router.navigate('/'))
    await waitFor(() => expect(calls('/api/continue')).toBe(2))
    expect(calls('/api/series')).toBe(2)
  })

  it('enregistre la page lue une seconde après, aussitôt en arrière-plan ou en quittant', async () => {
    const url = `/api/volumes/${VOLUME}/progress`
    const fetch = serve({}, { [url]: () => json(progress(0)) })
    const { unmount } = renderAt(`/read/${VOLUME}`)
    await screen.findByRole('img', { name: 'Page 1 sur 3' })
    // Feuilleter n'envoie que la page où l'on s'arrête.
    await userEvent.keyboard('{ArrowRight}{ArrowRight}')
    expect(sent(fetch, 'PUT')).toEqual([])
    await waitFor(() => expect(sent(fetch, 'PUT')).toEqual([[url, { page_id: 'p3' }]]), { timeout: 2000 })
    expect(fetch.mock.calls.find(([, init]) => init?.method === 'PUT')?.[1]).toMatchObject({ keepalive: true })
    // Onglet en arrière-plan : tout de suite, sans attendre la seconde.
    await userEvent.keyboard('{ArrowLeft}')
    Object.defineProperty(document, 'visibilityState', { configurable: true, value: 'hidden' })
    act(() => void document.dispatchEvent(new Event('visibilitychange')))
    Reflect.deleteProperty(document, 'visibilityState')
    expect(sent(fetch, 'PUT').at(-1)).toEqual([url, { page_id: 'p2' }])
    // Quitter le lecteur aussi.
    await userEvent.keyboard('{ArrowLeft}')
    unmount()
    expect(sent(fetch, 'PUT').at(-1)).toEqual([url, { page_id: 'p1' }])
    expect(sent(fetch, 'PUT')).toHaveLength(3)
  })

  it('en manga, tourne les pages de gauche à droite si le réglage le demande, sans changer l’ordre des pages', async () => {
    const fetch = serve(
      { settings: settings('rtl', 'double', 'ltr') },
      {
        [`/api/volumes/${VOLUME}/pages`]: () => json([page(1), page(2), page(3)]),
        '/api/series/7/settings': () => json(settings('rtl', 'double', 'rtl')),
      },
    )
    renderAt(`/read/${VOLUME}`)
    await screen.findByRole('img', { name: 'Page 1 sur 3' })
    // Flèche droite et tap à droite avancent ; la double page reste lue de droite à gauche.
    await userEvent.keyboard('{ArrowRight}')
    const pair = await screen.findAllByRole('img', { name: /^Page [23] sur 3/ })
    // Paire affichée de droite à gauche (page 2 à droite) : sens de lecture inchangé.
    expect(pair).toHaveLength(2)
    expect(pair[0].closest('.flex-row-reverse')).not.toBeNull()
    fireEvent.pointerDown(main(), { clientX: 50, clientY: 300 })
    fireEvent.pointerUp(main(), { clientX: 50, clientY: 300 })
    expect(await screen.findByRole('img', { name: 'Page 1 sur 3' })).toBeInTheDocument()
    fireEvent.pointerDown(main(), { clientX: 850, clientY: 300 })
    fireEvent.pointerUp(main(), { clientX: 850, clientY: 300 })
    expect(await screen.findAllByRole('img', { name: /^Page [23] sur 3/ })).toHaveLength(2)
    // Le curseur et les boutons suivent aussi : « Page suivante » à droite, curseur de gauche à droite.
    await showControls()
    const toolbar = screen.getByRole('toolbar')
    const buttons = within(toolbar).getAllByRole('button', { name: /^Page (suivante|précédente)$/ })
    expect(buttons.map((b) => b.getAttribute('aria-label'))).toEqual(['Page précédente', 'Page suivante'])
    expect(within(toolbar).getByRole('slider').closest('[dir]')).toHaveAttribute('dir', 'ltr')
    // Le panneau Affichage le change pour la série.
    await userEvent.click(screen.getByRole('button', { name: 'Affichage' }))
    expect(await screen.findByRole('radio', { name: 'Toucher à droite avance' })).toHaveAttribute('aria-checked', 'true')
    await userEvent.click(screen.getByRole('radio', { name: 'Toucher à gauche avance' }))
    expect(sent(fetch, 'PATCH')).toEqual([['/api/series/7/settings', { page_turn: 'rtl' }]])
  })

  it('le sens de lecture et la disposition choisis sont retenus pour la série', async () => {
    vi.stubGlobal('scrollTo', vi.fn())
    const fetch = serve({ settings: settings('rtl') }, { '/api/series/7/settings': () => json(settings('ltr')) })
    renderAt(`/read/${VOLUME}`)
    await screen.findByRole('img', { name: 'Page 1 sur 3' })
    await showControls()
    await userEvent.click(screen.getByRole('button', { name: 'Affichage' }))
    expect(await screen.findByRole('radio', { name: 'Manga' })).toHaveAttribute('aria-checked', 'true')
    await userEvent.click(screen.getByRole('radio', { name: 'BD' }))
    await userEvent.click(screen.getByRole('radio', { name: 'Double' }))
    expect(sent(fetch, 'PATCH')).toEqual([
      ['/api/series/7/settings', { reading_mode: 'ltr' }],
      ['/api/series/7/settings', { page_layout: 'double' }],
    ])
    // Appliqués tout de suite : en BD, la flèche droite avance.
    await userEvent.keyboard('{Escape}{Escape}{ArrowRight}')
    expect(screen.getByRole('img', { name: /^Page 2 sur 3/ })).toBeInTheDocument()
    // Webtoon : le lecteur passe en défilement vertical, et le panneau y reste pour en revenir.
    await showControls()
    await userEvent.click(screen.getByRole('button', { name: 'Affichage' }))
    await userEvent.click(await screen.findByRole('radio', { name: 'Webtoon' }))
    expect(await screen.findByRole('navigation', { name: 'Fin du tome' })).toBeInTheDocument()
    expect(sent(fetch, 'PATCH').at(-1)).toEqual(['/api/series/7/settings', { reading_mode: 'vertical' }])
    await showControls()
    await userEvent.click(screen.getByRole('button', { name: 'Affichage' }))
    expect(await screen.findByRole('radio', { name: 'Webtoon' })).toHaveAttribute('aria-checked', 'true')
  })

  it('un échec d’enregistrement est signalé, sans bloquer la lecture', async () => {
    // Aucune réponse prévue pour la progression ni les réglages : le serveur répond 404.
    const fetch = serve()
    renderAt(`/read/${VOLUME}`)
    await screen.findByRole('img', { name: 'Page 1 sur 3' })
    expect(await screen.findByText("La page lue n'a pas pu être enregistrée", {}, { timeout: 2000 })).toBeInTheDocument()
    await showControls()
    await userEvent.click(screen.getByRole('button', { name: 'Affichage' }))
    await userEvent.click(await screen.findByRole('radio', { name: 'Manga' }))
    expect(await screen.findByText("Le réglage n'a pas pu être enregistré pour la série")).toBeInTheDocument()
    // Le réglage reste appliqué pour la séance, même quand le tome est redemandé au serveur
    // (retour sur l'onglet) : en manga, la flèche gauche avance.
    const asked = fetch.mock.calls.filter(([url]) => url === `/api/volumes/${VOLUME}`).length
    await act(async () => void window.dispatchEvent(new Event('visibilitychange')))
    await waitFor(() => expect(fetch.mock.calls.filter(([url]) => url === `/api/volumes/${VOLUME}`).length).toBeGreaterThan(asked))
    await userEvent.keyboard('{Escape}{Escape}{ArrowLeft}')
    expect(screen.getByRole('img', { name: /^Page 2 sur 3/ })).toBeInTheDocument()
  })

  it('fait de la page affichée la couverture de la série, et le dit', async () => {
    const fetch = serve({}, { '/api/series/7': (init?: RequestInit) => json(init?.method === 'PATCH' ? { ...twoVolumes, metadata: { ...NO_METADATA, cover_page_id: 'p1' } } : twoVolumes) })
    renderAt(`/read/${VOLUME}`)
    await screen.findByRole('img', { name: 'Page 1 sur 3' })
    // Plein écran, sans barre d'onglets : les notifications ne s'en écartent pas.
    expect(document.querySelector('[data-reader]')).not.toBeNull()
    await showControls()
    await userEvent.click(screen.getByRole('button', { name: 'Affichage' }))
    await userEvent.click(await screen.findByRole('button', { name: 'Utiliser comme couverture de la série' }))
    expect(await screen.findByText('Couverture de la série changée')).toBeInTheDocument()
    const patch = fetch.mock.calls.find(([url, init]) => url === '/api/series/7' && init?.method === 'PATCH')
    expect(JSON.parse(String(patch?.[1]?.body))).toEqual({ cover_page_id: 'p1' })
  })

  it('fait de la page affichée la couverture du tome, et le dit', async () => {
    const fetch = serve({}, { [`/api/volumes/${VOLUME}`]: () => json(volume('ltr')) })
    renderAt(`/read/${VOLUME}?page=p3`)
    await screen.findByRole('img', { name: 'Page 3 sur 3' })
    await showControls()
    await userEvent.click(screen.getByRole('button', { name: 'Affichage' }))
    await userEvent.click(await screen.findByRole('button', { name: 'Utiliser comme couverture du tome' }))
    expect(await screen.findByText('Couverture du tome changée')).toBeInTheDocument()
    expect(sent(fetch, 'PATCH')).toEqual([[`/api/volumes/${VOLUME}`, { cover_page_id: 'p3' }]])
  })

  it('un compte lecteur ne voit pas les boutons de couverture', async () => {
    serve()
    renderAt(`/read/${VOLUME}`, { auth: { setup_required: false, user: READER } })
    await screen.findByRole('img', { name: 'Page 1 sur 3' })
    await showControls()
    await userEvent.click(screen.getByRole('button', { name: 'Affichage' }))
    await screen.findByRole('slider', { name: 'Luminosité' })
    expect(screen.queryByRole('button', { name: /^Utiliser comme couverture/ })).toBeNull()
  })

  it('après la dernière page, les commandes proposent le tome suivant', async () => {
    serve()
    const { router } = renderAt(`/read/${VOLUME}?page=p3`)
    await screen.findByRole('img', { name: 'Page 3 sur 3' })
    const toolbar = screen.getByRole('toolbar', { hidden: true })
    // Dès la dernière page (une fois la série connue), le bouton est dans la barre.
    expect(await within(toolbar).findByRole('link', { name: 'Tome suivant' })).toHaveAttribute('href', `/read/${NEXT}`)
    expect(toolbar).toHaveClass('invisible')
    await userEvent.keyboard('{ArrowRight}')
    expect(toolbar).not.toHaveClass('invisible')
    await userEvent.click(within(toolbar).getByRole('link', { name: 'Tome suivant' }))
    expect(router.state.location.pathname).toBe(`/read/${NEXT}`)
  })

  it('après la dernière page, les commandes s’ouvrent même si la série n’est pas encore connue', async () => {
    let answer = () => {}
    const late = new Promise<Response>((done) => (answer = () => done(json(twoVolumes))))
    serve({}, { '/api/series/7': () => late })
    renderAt(`/read/${VOLUME}?page=p3`)
    await screen.findByRole('img', { name: 'Page 3 sur 3' })
    await userEvent.keyboard('{ArrowRight}')
    const toolbar = screen.getByRole('toolbar')
    expect(toolbar).not.toHaveClass('invisible')
    expect(within(toolbar).queryByRole('link', { name: 'Tome suivant' })).toBeNull()
    answer()
    expect(await within(toolbar).findByRole('link', { name: 'Tome suivant' })).toHaveAttribute('href', `/read/${NEXT}`)
  })

  it('un tome suivant en erreur reste proposé, mais signalé', async () => {
    serve({}, { '/api/series/7': () => json({ ...twoVolumes, volumes: [series.volumes[0], { ...twoVolumes.volumes[1], status: 'error' }] }) })
    renderAt(`/read/${VOLUME}?page=p3`)
    await screen.findByRole('img', { name: 'Page 3 sur 3' })
    const toolbar = screen.getByRole('toolbar', { hidden: true })
    expect(await within(toolbar).findByRole('link', { name: 'Tome suivant (en erreur)' })).toHaveAttribute('href', `/read/${NEXT}`)
  })
})

describe('zoom', () => {
  it('à la souris : double-clic au centre, clic sans effet, sortie par double-clic, Échap ou page tournée', async () => {
    // jsdom n'a pas la capture du pointeur (glisser pour se déplacer, vérifié en e2e).
    Element.prototype.setPointerCapture = () => {}
    api('ltr')
    renderAt(`/read/${VOLUME}`)
    await screen.findByRole('img', { name: 'Page 1 sur 3' })
    const click = (x: number) => {
      fireEvent.pointerDown(main(), { clientX: x, clientY: 300, pointerType: 'mouse', button: 0 })
      fireEvent.pointerUp(main(), { clientX: x, clientY: 300, pointerType: 'mouse', button: 0 })
    }
    const doubleClick = (x: number) => fireEvent.doubleClick(main(), { clientX: x, clientY: 300 })
    const wait = () => act(() => new Promise((done) => setTimeout(done, 350)))
    // Sur un côté, le double-clic ne zoome pas (chaque clic y tourne déjà la page).
    doubleClick(850)
    expect(main()).toHaveClass('overflow-hidden')
    click(450)
    click(460)
    doubleClick(460)
    // Deux fois la place de l'écran (2048×1536) : page de 1 024 px, demandée en 1 080.
    expect(img()).toHaveAttribute('src', '/api/pages/p1/image?w=1080&f=avif')
    expect(img()).toHaveStyle({ width: '1024px' })
    expect(main()).toHaveClass('overflow-auto')
    // Zoomée, un écran tactile (PC) s'y déplace aussi au doigt.
    expect(main()).toHaveStyle({ touchAction: 'manipulation' })
    // Le double-clic n'a pas montré les commandes.
    await wait()
    expect(screen.getByRole('toolbar', { hidden: true })).toHaveClass('invisible')
    // Zoomé, un clic sur le côté ne tourne pas la page ; un double-clic, n'importe où, en sort.
    click(850)
    expect(img()).toHaveAccessibleName('Page 1 sur 3')
    doubleClick(850)
    expect(main()).toHaveClass('overflow-hidden')
    // Échap en sort aussi.
    doubleClick(450)
    expect(main()).toHaveClass('overflow-auto')
    await userEvent.keyboard('{Escape}')
    expect(main()).toHaveClass('overflow-hidden')
    // Tourner la page quitte le zoom.
    doubleClick(450)
    await userEvent.keyboard('{ArrowRight}')
    expect(screen.getByRole('img', { name: /^Page 2 sur 3/ })).toBeInTheDocument()
    expect(main()).toHaveClass('overflow-hidden')
  })

  it('au doigt : plus de zoom au double tap, le pincement du navigateur seul', async () => {
    // `visualViewport` : l'échelle du zoom visuel (pincement), et son événement `resize`.
    const viewport = Object.assign(new EventTarget(), { scale: 1 })
    vi.stubGlobal('visualViewport', viewport)
    api('ltr')
    renderAt(`/read/${VOLUME}`)
    await screen.findByRole('img', { name: 'Page 1 sur 3' })
    const tap = (x: number) => {
      fireEvent.pointerDown(main(), { clientX: x, clientY: 300, pointerType: 'touch' })
      fireEvent.pointerUp(main(), { clientX: x, clientY: 300, pointerType: 'touch' })
    }
    tap(450)
    tap(450)
    // Chrome sur Android fait de ces deux taps un `dblclick` : il ne zoome pas pour autant.
    fireEvent.doubleClick(main(), { clientX: 450, clientY: 300 })
    expect(main()).toHaveClass('overflow-hidden')
    expect(main()).toHaveStyle({ touchAction: 'pinch-zoom' })
    // Pincée par le navigateur : le déplacement au doigt lui revient aussi, et un tap sur le côté
    // ne tourne pas la page ; dézoomée, tout redevient comme avant.
    viewport.scale = 2
    act(() => void viewport.dispatchEvent(new Event('resize')))
    expect(main()).toHaveStyle({ touchAction: 'manipulation' })
    tap(850)
    expect(img()).toHaveAccessibleName('Page 1 sur 3')
    viewport.scale = 1
    act(() => void viewport.dispatchEvent(new Event('resize')))
    expect(main()).toHaveStyle({ touchAction: 'pinch-zoom' })
    tap(850)
    expect(screen.getByRole('img', { name: /^Page 2 sur 3/ })).toBeInTheDocument()
  })
})

describe('marque-pages', () => {
  /** Marque-pages tenus par le faux serveur, comme le vrai : un par page. */
  function bookmarksApi(initial: { id: number; page: number; note: string }[] = []) {
    let list = initial.map(({ id, page, note }) => ({ id, volume_id: VOLUME, page_id: `p${page}`, ordinal: page - 1, note, created_at: '' }))
    let next = 100
    const fetch = mockApi({
      [`/api/volumes/${VOLUME}`]: () => json(volume('ltr')),
      [`/api/volumes/${VOLUME}/pages`]: () => json([page(1), page(2), page(3)]),
      '/api/series/7': () => json(series),
      [`/api/volumes/${VOLUME}/bookmarks`]: (init?: RequestInit) => {
        if (init?.method !== 'POST') return json(list)
        const body = JSON.parse(String(init.body))
        const added = { id: next++, volume_id: VOLUME, page_id: body.page_id, ordinal: Number(body.page_id.slice(1)) - 1, note: body.note, created_at: '' }
        list = [...list, added].sort((a, b) => a.ordinal - b.ordinal)
        return json(added, 201)
      },
    })
    // `/api/bookmarks/{id}` : la route dépend du numéro, servie à part.
    const base = fetch.getMockImplementation()!
    fetch.mockImplementation(async (input, init) => {
      const match = String(input).match(/^\/api\/bookmarks\/(\d+)$/)
      if (!match) return base(input, init)
      const id = Number(match[1])
      if (init?.method === 'DELETE') {
        list = list.filter((b) => b.id !== id)
        return new Response(null, { status: 204 })
      }
      const note = JSON.parse(String(init?.body)).note
      list = list.map((b) => (b.id === id ? { ...b, note } : b))
      return json(list.find((b) => b.id === id))
    })
    return fetch
  }
  const calls = (fetch: ReturnType<typeof mockApi>) =>
    fetch.mock.calls
      .filter(([url, init]) => String(url).includes('bookmarks') && init?.method !== undefined && init.method !== 'GET')
      .map(([url, init]) => `${init?.method} ${url}${init?.body ? ` ${init.body}` : ''}`)

  it('marque la page affichée, la retrouve dans le panneau, annote, y va et retire', async () => {
    const fetch = bookmarksApi([{ id: 1, page: 3, note: 'fin' }])
    renderAt(`/read/${VOLUME}`)
    await screen.findByRole('img', { name: 'Page 1 sur 3' })
    await showControls()
    const mark = screen.getByRole('button', { name: 'Marquer cette page' })
    expect(mark).toHaveAttribute('aria-pressed', 'false')
    await userEvent.click(mark)
    expect(await screen.findByText('Page marquée')).toBeInTheDocument()
    expect(await screen.findByRole('button', { name: 'Retirer le marque-page de cette page' })).toHaveAttribute('aria-pressed', 'true')

    await userEvent.click(screen.getByRole('button', { name: 'Marque-pages du tome (2)' }))
    const note = await screen.findByRole('textbox', { name: 'Note de la page 1' })
    expect(screen.getByRole('textbox', { name: 'Note de la page 3' })).toHaveValue('fin')
    await userEvent.type(note, '  début {Enter}')
    await waitFor(() => expect(calls(fetch)).toContain('PATCH /api/bookmarks/100 {"note":"début"}'))
    // Sans changement, rien n'est envoyé.
    await userEvent.click(screen.getByRole('textbox', { name: 'Note de la page 3' }))
    await userEvent.tab()
    await userEvent.click(screen.getByRole('button', { name: 'Page 3' }))
    expect(await screen.findByRole('img', { name: 'Page 3 sur 3' })).toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'Retirer le marque-page de la page 3' }))
    await waitFor(() => expect(screen.queryByRole('textbox', { name: 'Note de la page 3' })).toBeNull())
    expect(calls(fetch)).toEqual([
      `POST /api/volumes/${VOLUME}/bookmarks {"page_id":"p1","note":""}`,
      'PATCH /api/bookmarks/100 {"note":"début"}',
      'DELETE /api/bookmarks/1',
    ])
  })

  it('retirer depuis la barre se rattrape avec « Annuler », note comprise', async () => {
    const fetch = bookmarksApi([{ id: 1, page: 1, note: 'à relire' }])
    renderAt(`/read/${VOLUME}`)
    await screen.findByRole('img', { name: 'Page 1 sur 3' })
    await showControls()
    await userEvent.click(await screen.findByRole('button', { name: 'Retirer le marque-page de cette page' }))
    // Clic seul : sonner capture le pointeur au `pointerdown`, que jsdom ne connaît pas.
    fireEvent.click(await screen.findByRole('button', { name: 'Annuler' }))
    expect(await screen.findByRole('button', { name: 'Retirer le marque-page de cette page' })).toBeInTheDocument()
    expect(calls(fetch)).toEqual(['DELETE /api/bookmarks/1', `POST /api/volumes/${VOLUME}/bookmarks {"page_id":"p1","note":"à relire"}`])
  })

  it('hors ligne : lecture seule', async () => {
    vi.spyOn(navigator, 'onLine', 'get').mockReturnValue(false)
    bookmarksApi([{ id: 1, page: 2, note: 'note' }])
    renderAt(`/read/${VOLUME}`)
    await screen.findByRole('img', { name: 'Page 1 sur 3' })
    await showControls()
    expect(screen.getByRole('button', { name: 'Marquer cette page' })).toBeDisabled()
    await userEvent.click(screen.getByRole('button', { name: /^Marque-pages du tome/ }))
    expect(await screen.findByText('Hors ligne : les marque-pages sont en lecture seule.')).toBeInTheDocument()
    expect(screen.getByRole('textbox', { name: 'Note de la page 2' })).toBeDisabled()
    expect(screen.getByRole('button', { name: 'Retirer le marque-page de la page 2' })).toBeDisabled()
  })

  it('un échec se dit, et un tome sans marque-page le dit aussi', async () => {
    const fetch = bookmarksApi()
    const base = fetch.getMockImplementation()!
    fetch.mockImplementation(async (input, init) =>
      init?.method === 'POST' ? json({ code: 'internal', message: 'x' }, 500) : base(input, init),
    )
    renderAt(`/read/${VOLUME}`)
    await screen.findByRole('img', { name: 'Page 1 sur 3' })
    await showControls()
    await userEvent.click(screen.getByRole('button', { name: 'Marque-pages du tome (0)' }))
    expect(await screen.findByText('Aucun marque-page dans ce tome.')).toBeInTheDocument()
    await userEvent.keyboard('{Escape}')
    await userEvent.click(screen.getByRole('button', { name: 'Marquer cette page' }))
    expect(await screen.findByText('Marque-page non enregistré')).toBeInTheDocument()
  })
})

describe('tome absent ou vide', () => {
  it('identifiant invalide : page introuvable', async () => {
    mockApi({})
    renderAt('/read/pas-un-hash')
    expect(await screen.findByRole('heading', { name: 'Page introuvable' })).toBeInTheDocument()
  })

  it('tome inconnu : erreur explicite', async () => {
    mockApi({})
    renderAt(`/read/${VOLUME}`)
    expect(await screen.findByRole('alert')).toHaveTextContent('Tome introuvable')
  })

  it('tome sans page : le dit et propose de revenir', async () => {
    api('ltr', [])
    renderAt(`/read/${VOLUME}`)
    expect(await screen.findByText("Ce tome n'a aucune page lisible.")).toBeInTheDocument()
    expect(screen.getByRole('link', { name: 'Retour' })).toHaveAttribute('href', '/series/7')
  })
})
