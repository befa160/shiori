import '@testing-library/jest-dom/vitest'
import { cleanup } from '@testing-library/react'
import { afterEach, beforeEach } from 'vitest'
import i18n from '@/i18n'

// jsdom n'a pas ces API du navigateur, utilisées par Radix (menu du Select, curseur du Slider).
Element.prototype.hasPointerCapture ??= () => false
Element.prototype.releasePointerCapture ??= () => {}
Element.prototype.scrollIntoView ??= () => {}
// `prefers-color-scheme` : appareil en sombre, sauf si un test remplace `matchMedia`.
globalThis.matchMedia ??= ((media: string) => ({
  matches: false,
  media,
  addEventListener() {},
  removeEventListener() {},
})) as unknown as typeof matchMedia
globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
}

// Sans mise en page, tout est à l'écran (grille des séries).
globalThis.IntersectionObserver ??= class {
  #callback: IntersectionObserverCallback
  constructor(callback: IntersectionObserverCallback) {
    this.#callback = callback
  }
  observe(target: Element) {
    this.#callback([{ target, isIntersecting: true } as IntersectionObserverEntry], this as unknown as IntersectionObserver)
  }
  unobserve() {}
  disconnect() {}
} as unknown as typeof IntersectionObserver

// Les tests lisent les textes en français, quelle que soit la langue de la machine.
// Le stockage local repart vide aussi avant chaque test : le lecteur démonté à la fin du test
// précédent garde sa dernière page hors ligne (fetch déjà restauré) après le nettoyage.
beforeEach(() => {
  localStorage.clear()
  return i18n.changeLanguage('fr')
})

// Sans `globals: true`, Testing Library ne démonte pas tout seul le rendu d'un test.
afterEach(cleanup)
