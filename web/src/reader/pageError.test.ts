import { afterEach, describe, expect, it, vi } from 'vitest'
import { json } from '@/test/render'
import { pageError } from './pageError'

afterEach(() => vi.unstubAllGlobals())

describe('cause d’une page qui ne s’affiche pas', () => {
  it('donne l’erreur du serveur, traduite', async () => {
    vi.stubGlobal('fetch', vi.fn(async () => json({ code: 'volume_changed', message: 'x' }, 409)))
    expect(await pageError('p1')).toBe('Le fichier a changé depuis le scan : à rescanner')
  })

  it('une page qui répond maintenant : rien à annoncer, et l’image n’est pas téléchargée', async () => {
    let signal: AbortSignal | undefined
    const fetch = vi.fn(async (_url: string, init?: RequestInit) => {
      signal = init?.signal ?? undefined
      return new Response('image', { status: 200 })
    })
    vi.stubGlobal('fetch', fetch)
    expect(await pageError('p1')).toBeNull()
    expect(signal?.aborted).toBe(true)
    // Hors du cache du service worker, qui la lirait sinon en entier.
    expect(fetch.mock.calls[0][1]?.cache).toBe('no-store')
  })

  it('serveur injoignable : un échec générique', async () => {
    vi.stubGlobal('fetch', vi.fn(async () => Promise.reject(new TypeError('Failed to fetch'))))
    expect(await pageError('p1')).toBe("Cette page n'a pas pu être affichée")
  })
})
