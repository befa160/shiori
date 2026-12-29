// PWA (lot 6.5a) : le service worker garde les pages vues et la dernière interface ; hors ligne,
// l'application s'ouvre encore et le dit.
import { expect, test } from '@playwright/test'

test('le service worker garde les pages lues et ouvre l’interface hors ligne', async ({ page, context, request }) => {
  const manifest = await (await request.get('/manifest.webmanifest')).json()
  expect(manifest).toMatchObject({ id: '/', display: 'standalone', start_url: '/' })

  // Premier chargement : le service worker s'installe ; il ne contrôle la page qu'au suivant.
  await page.goto('/')
  await page.evaluate(() => navigator.serviceWorker.ready)
  await page.reload()
  expect(await page.evaluate(() => navigator.serviceWorker.controller !== null)).toBe(true)

  const [library] = await (await request.get('/api/libraries')).json()
  const [series] = await (await request.get(`/api/libraries/${library.id}/series`)).json()
  const [volume] = (await (await request.get(`/api/series/${series.id}`)).json()).volumes
  await page.goto(`/read/${volume.volume_id}`)
  await expect(page.getByRole('img', { name: /^Page 1 sur / })).toBeVisible()
  // La page affichée et les suivantes préchargées sont gardées.
  await expect
    .poll(() => page.evaluate(async () => (await (await caches.open('shiori-images-v1')).keys()).map((r) => new URL(r.url).pathname)))
    .toContainEqual(expect.stringMatching(/^\/api\/pages\/[0-9a-f]+\/image$/))

  await context.setOffline(true)
  await page.goto('/')
  await expect(page.getByRole('status').filter({ hasText: 'Hors ligne' })).toBeVisible()
  await expect(page.getByRole('navigation', { name: 'Navigation principale' }).first()).toBeVisible()
  await context.setOffline(false)
})

test('l’interface s’ouvre hors ligne dès la première visite, sans avoir été rechargée', async ({ page, context }) => {
  await page.goto('/')
  await page.evaluate(() => navigator.serviceWorker.ready)
  await context.setOffline(true)
  await page.goto('/')
  await expect(page.getByRole('navigation', { name: 'Navigation principale' }).first()).toBeVisible()
  await context.setOffline(false)
})

test('l’interface s’ouvre quand le réseau échoue alors que le navigateur se croit en ligne', async ({ page, context }) => {
  await page.goto('/')
  await page.evaluate(() => navigator.serviceWorker.ready)
  await page.reload()
  // Réseau mobile sans données : `navigator.onLine` reste vrai, chaque requête échoue.
  await context.route('**/*', (route) => route.abort('internetdisconnected'))
  await page.goto('/')
  expect(await page.evaluate(() => navigator.onLine)).toBe(true)
  await expect(page.getByRole('navigation', { name: 'Navigation principale' }).first()).toBeVisible()
  await context.unrouteAll()
})

test('l’interface s’ouvre hors ligne quand le réseau ne répond plus (antenne sans débit)', async ({ page, context }) => {
  await page.goto('/')
  await page.evaluate(() => navigator.serviceWorker.ready)
  await page.reload()
  // Chaque requête reste en attente, sans jamais échouer.
  await context.route('**/*', () => {})
  await page.goto('/', { waitUntil: 'commit' })
  await expect(page.getByRole('navigation', { name: 'Navigation principale' }).first()).toBeVisible({ timeout: 15_000 })
  await context.unrouteAll({ behavior: 'ignoreErrors' })
})

test('un serveur lent mais en ligne ouvre l’interface gardée sans la couper de l’API', async ({ page, context, request }) => {
  const [library] = await (await request.get('/api/libraries')).json()
  const [series] = await (await request.get(`/api/libraries/${library.id}/series`)).json()
  await page.goto('/')
  await page.evaluate(() => navigator.serviceWorker.ready)
  await page.reload()
  // Seule la page (index.html) traîne, au-delà du délai de la navigation ; l'API répond.
  await context.route(
    (url) => url.pathname.startsWith('/series/'),
    async (route) => {
      await new Promise((resolve) => setTimeout(resolve, 6000))
      await route.continue()
    },
  )
  await page.goto(`/series/${series.id}`, { waitUntil: 'commit' })
  await expect(page.getByRole('heading', { level: 1, name: series.name })).toBeVisible({ timeout: 15_000 })
  await context.unrouteAll({ behavior: 'ignoreErrors' })
})

test('un tome téléchargé se lit sans réseau, et la page lue part au retour du réseau', async ({ page, context, request }) => {
  const [library] = await (await request.get('/api/libraries')).json()
  const [series] = await (await request.get(`/api/libraries/${library.id}/series`)).json()
  const detail = await (await request.get(`/api/series/${series.id}`)).json()
  const volume = detail.volumes[0]
  await request.delete(`/api/volumes/${volume.volume_id}/progress`)

  await page.goto('/')
  await page.evaluate(() => navigator.serviceWorker.ready)
  await page.goto(`/series/${series.id}`)
  const main = page.getByRole('main')
  // Le menu du premier tome (la page a aussi le menu de la série, avant les tomes).
  await main.getByRole('region', { name: 'Tomes' }).getByRole('button', { name: /^Actions pour / }).first().click()
  await page.getByRole('menuitem', { name: 'Télécharger pour lire hors ligne' }).click()
  await expect(main.getByText('Téléchargé')).toBeVisible()

  // Mise à jour de Shiori depuis le téléchargement : le code du lecteur a changé de nom, il est
  // repris au lancement suivant, sans ouvrir de tome.
  const reader = () =>
    page.evaluate(async () => (await (await caches.open('shiori-shell-v1')).keys()).filter((r) => r.url.includes('/assets/Reader-')).length)
  await page.evaluate(async () => {
    const shell = await caches.open('shiori-shell-v1')
    for (const key of await shell.keys()) if (key.url.includes('/assets/Reader-')) await shell.delete(key)
  })
  expect(await reader()).toBe(0)
  // Un fichier déjà en mémoire ne repasserait pas par le service worker ; un nouveau nom, si.
  await (await context.newCDPSession(page)).send('Network.clearBrowserCache')
  await page.goto('/')
  await expect.poll(reader).toBe(1)

  await context.setOffline(true)
  await page.goto('/downloads')
  await page.getByRole('link', { name: new RegExp(`^Lire ${detail.name}`) }).first().click()
  // Chaque page affichée vient du cache, jamais d'erreur ni d'image vide.
  const images = page.getByRole('main').getByRole('img', { name: /^Page \d+ sur / })
  for (let step = 0; step < 3; step++) {
    await expect(images.first()).toBeVisible()
    await expect
      .poll(() => images.evaluateAll((all) => all.every((i) => (i as HTMLImageElement).complete && (i as HTMLImageElement).naturalWidth > 0)))
      .toBe(true)
    await page.keyboard.press('PageDown')
  }
  // La page lue attend le réseau sur l'appareil, dans la file du compte…
  const pending = () =>
    page.evaluate(() =>
      Object.keys(localStorage)
        .filter((k) => k.startsWith('shiori.pendingProgress.'))
        .map((k) => localStorage.getItem(k))
        .join(),
    )
  await expect.poll(pending).toContain(volume.volume_id)
  // … et part au retour du réseau.
  await context.setOffline(false)
  await page.evaluate(() => dispatchEvent(new Event('online')))
  await expect.poll(async () => (await (await request.get(`/api/volumes/${volume.volume_id}`)).json()).progress?.ordinal).toBeGreaterThan(0)
})

test('un tome téléchargé se lit quand le réseau ne répond plus une fois l’interface ouverte', async ({ page, context, request }) => {
  const [library] = await (await request.get('/api/libraries')).json()
  const [series] = await (await request.get(`/api/libraries/${library.id}/series`)).json()
  const detail = await (await request.get(`/api/series/${series.id}`)).json()
  await request.delete(`/api/volumes/${detail.volumes[0].volume_id}/progress`)

  await page.setViewportSize({ width: 800, height: 1280 })
  await page.goto('/')
  await page.evaluate(() => navigator.serviceWorker.ready)
  await page.goto(`/series/${series.id}`)
  const main = page.getByRole('main')
  await main.getByRole('region', { name: 'Tomes' }).getByRole('button', { name: /^Actions pour / }).first().click()
  await page.getByRole('menuitem', { name: 'Télécharger pour lire hors ligne' }).click()
  await expect(main.getByText('Téléchargé')).toBeVisible()
  await page.goto('/downloads')

  // Antenne sans débit, interface déjà ouverte : aucune navigation ne met le réseau en doute.
  await context.route('**/*', () => {})
  // Écran tourné depuis le téléchargement : le lecteur demande les pages dans une autre taille.
  await page.setViewportSize({ width: 1280, height: 720 })
  const resized = page.waitForRequest(/\/image\?w=480&/)
  await page.getByRole('link', { name: new RegExp(`^Lire ${detail.name}`) }).first().click()
  const images = page.getByRole('main').getByRole('img', { name: /^Page \d+ sur / })
  for (let step = 0; step < 3; step++) {
    await expect(images.first()).toBeVisible({ timeout: 15_000 })
    await expect
      .poll(() => images.evaluateAll((all) => all.every((i) => (i as HTMLImageElement).complete && (i as HTMLImageElement).naturalWidth > 0)), { timeout: 10_000 })
      .toBe(true)
    await page.keyboard.press('PageDown')
  }
  await resized
  await context.unrouteAll({ behavior: 'ignoreErrors' })
})
