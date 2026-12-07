import { QueryClientProvider } from '@tanstack/react-query'
import { fireEvent, render } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import type { Library } from '@/api/types'
import { createQueryClient } from '@/lib/query'
import { Cover } from './Covers'

const libraries: Library[] = [
  { id: 1, name: 'Mangas', root: '/m', kind: 'manga', watch: true, series_count: 1, volume_count: 1 },
  { id: 2, name: 'BD', root: '/b', kind: 'comics', watch: true, series_count: 1, volume_count: 1 },
  { id: 3, name: 'Webtoons', root: '/w', kind: 'webtoon', watch: true, series_count: 1, volume_count: 1 },
]

/** Couverture chargée avec une image de `width` × `height`. */
function loaded(width: number, height: number, props: { libraryId?: number; imageId?: string }) {
  const queryClient = createQueryClient({ retry: false, staleTime: Infinity })
  queryClient.setQueryData(['libraries'], libraries)
  const { container } = render(
    <QueryClientProvider client={queryClient}>
      <Cover pageId="p1" title="Titre" eager {...props} />
    </QueryClientProvider>,
  )
  const img = container.querySelector('img') as HTMLImageElement
  Object.defineProperty(img, 'naturalWidth', { value: width })
  Object.defineProperty(img, 'naturalHeight', { value: height })
  fireEvent.load(img)
  return img
}

describe('double couverture', () => {
  it('garde la face avant : à gauche en manga, à droite en BD', () => {
    const manga = loaded(1800, 1200, { libraryId: 1 })
    expect(manga.dataset.side).toBe('object-left')
    expect(manga.sizes).toContain('24rem')
    expect(manga.srcset).toContain('w=1080')
    expect(loaded(1800, 1200, { libraryId: 2 }).dataset.side).toBe('object-right')
  })

  it('laisse centrées une page portrait, un webtoon et une couverture de source', () => {
    for (const img of [
      loaded(1200, 1800, { libraryId: 1 }),
      loaded(1800, 1200, { libraryId: 3 }),
      loaded(1800, 1200, { libraryId: 1, imageId: 'a'.repeat(64) }),
      loaded(1800, 1200, {}),
    ]) {
      expect(img.dataset.side).toBeUndefined()
      expect(img.sizes).toContain('12rem')
    }
  })
})
