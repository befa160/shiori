import { describe, expect, it } from 'vitest'
import { docsUrl } from './docs'

describe('lien vers la documentation', () => {
  it('suit la langue de l’interface, anglais à la racine', () => {
    expect(docsUrl('en')).toBe('https://befa160.github.io/shiori/')
    expect(docsUrl('fr')).toBe('https://befa160.github.io/shiori/fr/')
    expect(docsUrl('fr-CA', 'guide/diagnostics')).toBe('https://befa160.github.io/shiori/fr/guide/diagnostics')
    expect(docsUrl('en-GB', 'guide/diagnostics')).toBe('https://befa160.github.io/shiori/guide/diagnostics')
  })
})
