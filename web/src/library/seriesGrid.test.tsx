import { act, screen } from '@testing-library/react'
import { expect, it, vi } from 'vitest'
import type { SeriesSummary } from '@/api/types'
import { json, mockApi, renderAt } from '@/test/render'

it('ne crée que les cartes proches de l’écran, garde tous les titres et la carte qui a le focus', async () => {
  let notify: IntersectionObserverCallback = () => {}
  const watched = new Set<Element>()
  vi.stubGlobal(
    'IntersectionObserver',
    class {
      constructor(callback: IntersectionObserverCallback) {
        notify = callback
      }
      observe = (element: Element) => watched.add(element)
      unobserve = (element: Element) => watched.delete(element)
    },
  )
  // L'observateur prévient, puis la carte est créée ou retirée à l'image suivante.
  const move = (element: Element, isIntersecting: boolean) =>
    act(async () => {
      notify([{ target: element, isIntersecting } as IntersectionObserverEntry], {} as IntersectionObserver)
      await new Promise((done) => requestAnimationFrame(done))
    })
  const list = Array.from({ length: 40 }, (_, i) => ({
    id: i + 1, name: `Série ${i + 1}`, library_id: 1, volume_count: 1, read_count: 0, page_count: 30, pages_read: 0,
    reading_status: 'unread', publication_status: null, created_at: '2026-01-01T00:00:00.000Z', last_read_at: null, to_read_at: null,
    cover_page_id: null, resume_volume_id: null, missing_volumes: null, cover_image_id: null, alt_titles: [], authors: [], tags: [],
  })) as SeriesSummary[]
  mockApi({ '/api/libraries': () => json([]), '/api/series': () => json(list) })
  const { unmount } = renderAt('/series')

  // Premier écran créé tout de suite ; plus loin, le titre seulement.
  expect(await screen.findByRole('link', { name: /^Série 12\b/ })).toBeInTheDocument()
  const far = screen.getByText('Série 40').closest('[role=listitem]')!
  expect(far.querySelector('a')).toBeNull()

  await move(far, true)
  const link = screen.getByRole('link', { name: /^Série 40\b/ })
  act(() => link.focus())
  await move(far, false)
  expect(link).toHaveFocus()
  act(() => link.blur())
  await move(far, false)
  expect(far.querySelector('a')).toBeNull()
  expect(far).toHaveTextContent('Série 40')

  // Entrée puis sortie avant l'image suivante : rien à créer.
  await act(async () => {
    const entry = (isIntersecting: boolean) => ({ target: far, isIntersecting }) as IntersectionObserverEntry
    notify([entry(true), entry(false)], {} as IntersectionObserver)
    await new Promise((done) => requestAnimationFrame(done))
  })
  expect(far.querySelector('a')).toBeNull()

  unmount()
  expect(watched.size).toBe(0)
  vi.unstubAllGlobals()
})
