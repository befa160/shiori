// Grande liste de séries : seules les cartes proches de l'écran sont créées, sans rien changer à
// l'usage (index, retour, filtre, clavier). La liste est simulée : en scanner une serait long.
import { expect, test } from '@playwright/test'

// Les requêtes passent par la page, pas par le service worker, pour être simulées.
test.use({ serviceWorkers: 'block', viewport: { width: 800, height: 1280 } })

test('une grande liste ne crée que les cartes proches et garde sa place', async ({ page }) => {
  const letters = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ'
  const list = Array.from({ length: 1040 }, (_, i) => ({
    id: i + 1, name: `${letters[Math.floor(i / 40)]}érie ${String(i + 1).padStart(4, '0')}${i % 7 ? '' : ' au titre bien trop long pour tenir sur une ligne'}`,
    library_id: 1, volume_count: 1, read_count: 0, page_count: 30, pages_read: 0, reading_status: 'unread', publication_status: null,
    created_at: '2026-01-01T00:00:00.000Z', last_read_at: null, to_read_at: null, cover_page_id: null, resume_volume_id: null,
    missing_volumes: null, cover_image_id: null, alt_titles: [], authors: [], tags: [],
  }))
  await page.route('**/api/series', (route) => route.fulfill({ json: list }))
  await page.goto('/series')
  const main = page.getByRole('main')
  const cards = main.locator('a[href^="/series/"]')
  const height = () => page.evaluate(() => document.documentElement.scrollHeight)
  await expect(main.getByRole('listitem').filter({ hasText: 'érie' })).toHaveCount(1040)
  await expect(cards.first()).toBeVisible()
  const before = await height()

  // Saut par l'index (réservé au clavier à cette taille) : la carte est créée, en haut de l'écran.
  await page.getByRole('button', { name: 'Aller à la lettre S' }).press('Enter')
  const target = main.getByRole('link', { name: /^Série 0721/ })
  await expect(target).toBeInViewport()
  expect(await cards.count()).toBeLessThan(150)
  expect(await height()).toBe(before)

  // Ouvrir puis revenir : même endroit.
  const y = await page.evaluate(() => scrollY)
  await target.click()
  await expect(page).toHaveURL(/\/series\/721$/)
  await page.goBack()
  await expect(target).toBeInViewport()
  expect(Math.abs((await page.evaluate(() => scrollY)) - y)).toBeLessThan(5)

  // Au clavier, la carte suivante existe toujours, même dans le bloc d'après.
  await target.focus()
  const seen = new Set<string>()
  for (let i = 0; i < 160; i++) {
    await page.keyboard.press('Tab')
    seen.add(await page.evaluate(() => document.activeElement?.closest('[role=listitem]')?.textContent ?? 'hors de la grille'))
  }
  expect(seen).not.toContain('hors de la grille')
  expect(seen.size).toBeGreaterThan(50)

  // Une série loin de l'écran, ramenée en tête par la recherche, a sa carte.
  await page.evaluate(() => scrollTo(0, 0))
  await expect(cards.first()).toBeInViewport()
  await expect(main.getByRole('link', { name: /^Bérie 0048/ })).toHaveCount(0)
  await main.getByRole('searchbox').fill('0048')
  await expect(main.getByRole('link', { name: /^Bérie 0048/ })).toBeInViewport()
})
