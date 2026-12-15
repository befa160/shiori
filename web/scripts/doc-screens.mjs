// Captures de la documentation (`docs/public/screens/{fr,en}`) : `npm run screens`.
// Une bibliothèque de démonstration par langue (titres inventés, couvertures dessinées ici), servie
// par un `shiori serve` jetable, sans aucune requête vers l'extérieur. Restent faites à la main :
// `ecran_installation` et `ecran_identifier` (sources en ligne).
import { execFileSync, spawn } from 'node:child_process'
import { mkdirSync, rmSync, writeFileSync } from 'node:fs'
import { dirname } from 'node:path'
import { fileURLToPath } from 'node:url'
import { crc32 } from 'node:zlib'
import { chromium } from '@playwright/test'

const at = (path) => fileURLToPath(new URL(path, import.meta.url))
const DATA = at('../node_modules/.cache/doc-screens')
const BASE = 'http://127.0.0.1:7881'
const EXE = at(`../../backend/target/debug/shiori${process.platform === 'win32' ? '.exe' : ''}`)
const PASSWORD = 'mot de passe de demo'

/** Titre (fr, en), auteur, genres, tomes présents, nombre officiel, teinte, motif. */
const MANGA = [
  ['Les Veilleurs du phare', 'Keepers of the Lighthouse', 'Aya Morikane', ['Mystery', 'Drama'], [1, 2, 3, 4, 5, 6], 6, 205, 'sea'],
  ['Brume écarlate', 'Scarlet Mist', 'Ren Takasugi', ['Action', 'Fantasy'], [1, 2, 4, 5, 8], 9, 355, 'peaks'],
  ['Le Jardin des automates', 'The Clockwork Garden', 'Noa Hisakawa', ['Sci-Fi', 'Adventure'], [1, 2, 3], 3, 150, 'moon'],
  ['Cap sur Orion', 'Bound for Orion', 'Jun Aramaki', ['Sci-Fi'], [1, 2, 3, 4], 12, 250, 'moon'],
  ['La Cantine de minuit douze', 'The Quarter-Past Canteen', 'Emi Sorano', ['Slice of Life', 'Comedy'], [1, 2], 5, 25, 'city'],
  ['Demi-volée', 'Half Volley', 'Kaito Uemura', ['Sports', 'Comedy'], [1, 2, 3, 4, 5], 18, 95, 'peaks'],
  ['Encre et tonnerre', 'Ink and Thunder', 'Shiho Kanzaki', ['Action', 'Historical'], [1, 2, 3], 7, 275, 'peaks'],
  ['Un été à Port-Vermeil', 'A Summer in Port-Vermeil', 'Lise Carrel', ['Romance', 'Drama'], [1, 2], 2, 15, 'sea'],
  ['Nocturne pour deux chats', 'Nocturne for Two Cats', 'Mio Hatake', ['Comedy', 'Slice of Life'], [1, 2, 3], 4, 230, 'city'],
  ['Zone sans étoiles', 'Starless Zone', 'Daigo Retsu', ['Sci-Fi', 'Mystery'], [1], 6, 300, 'city'],
]
const COMICS = [
  ['Capitaine Lanterne', 'Captain Lantern', 'Hugo Delmas', ['Adventure'], [1, 2, 3, 4], 4, 40, 'sea'],
  ['Les Toits de Marlange', 'The Rooftops of Marlange', 'Inès Vautrin', ['Mystery'], [1, 2], 3, 190, 'city'],
  ['Trois renards', 'Three Foxes', 'Paul Aubier', ['Comedy'], [1, 2, 3], 3, 12, 'peaks'],
]
const SUMMARY = {
  fr: 'Sur un îlot que les cartes ont oublié, deux sœurs entretiennent un phare dont la lumière attire autre chose que des navires. Chaque nuit, quelqu’un frappe à la porte ; chaque matin, une page du registre a disparu. Quand un cartographe échoue sur la grève avec le registre complet, elles doivent choisir entre la vérité et la marée.',
  en: 'On an islet the maps forgot, two sisters tend a lighthouse whose beam draws more than ships. Every night someone knocks; every morning a page of the logbook is gone. When a mapmaker washes ashore carrying the whole logbook, they must choose between the truth and the tide.',
}

// --- Dessins -------------------------------------------------------------------------------------

const range = (n, f) => Array.from({ length: n }, (_, i) => f(i)).join('')
const escape = (text) => text.replace(/&/g, '&amp;').replace(/</g, '&lt;')
/** Suite fixe de nombres entre 0 et 1 : les mêmes dessins à chaque lancement. */
const random = (seed) => () => (seed = (seed * 16807) % 2147483647) / 2147483647

function scene(motif, hue, seed, w = 600, h = 900) {
  const r = random(seed + 7)
  const tone = (l, s = 55, shift = 0) => `hsl(${hue + shift} ${s}% ${l}%)`
  const sky = `<defs><linearGradient id="g" x2="0" y2="1"><stop stop-color="${tone(14)}"/><stop offset="1" stop-color="${tone(58, 65, 25)}"/></linearGradient></defs><rect width="${w}" height="${h}" fill="url(#g)"/>`
  const disc = `<circle cx="${w * (0.3 + r() * 0.4)}" cy="${h * 0.42}" r="${w * 0.22}" fill="${tone(86, 80, 35)}"/>`
  const stars = range(40, () => `<circle cx="${r() * w}" cy="${r() * h * 0.5}" r="${1 + r() * 2}" fill="#fff" opacity=".7"/>`)
  const ridge = (y, l) => `<path d="M0 ${h}V${y}${range(8, (i) => `L${((i + 1) * w) / 8} ${y - 110 + r() * 170}`)}V${h}Z" fill="${tone(l)}"/>`
  const layers = {
    peaks: () => disc + ridge(h * 0.55, 34) + ridge(h * 0.68, 23) + ridge(h * 0.82, 12),
    moon: () => stars + disc + `<ellipse cx="${w / 2}" cy="${h * 0.42}" rx="${w * 0.42}" ry="34" fill="none" stroke="${tone(80, 70, 35)}" stroke-width="8" transform="rotate(-14 ${w / 2} ${h * 0.42})"/>` + ridge(h * 0.8, 13),
    sea: () => disc + range(9, (i) => `<path d="M0 ${h * 0.6 + i * 40}q${w / 8} ${-26 + r() * 10} ${w / 4} 0t${w / 4} 0t${w / 4} 0t${w / 4} 0V${h}H0Z" fill="${tone(40 - i * 3.6)}"/>`) + `<path d="M${w * 0.7} ${h * 0.62}l12-210h36l12 210Z" fill="${tone(92, 20)}"/><rect x="${w * 0.7 + 8}" y="${h * 0.62 - 244}" width="44" height="36" fill="${tone(70, 90, 35)}"/>`,
    city: () => stars + disc + range(11, (i) => { const top = h * (0.5 + r() * 0.25); return `<rect x="${(i * w) / 11}" y="${top}" width="${w / 11 + 1}" height="${h}" fill="${tone(10 + (i % 3) * 5)}"/>` + range(7, (k) => (r() > 0.45 ? `<rect x="${(i * w) / 11 + 14}" y="${top + 22 + k * 38}" width="20" height="16" fill="${tone(78, 85, 35)}"/>` : '')) }),
  }
  return sky + layers[motif]()
}

function cover(title, author, number, hue, motif) {
  const lines = title.split(' ').reduce((all, word) => {
    if ((all.at(-1) + word).length < 13) all[all.length - 1] += ` ${word}`
    else all.push(word)
    return all
  }, [''])
  const text = lines.filter(Boolean).map((l, i) => `<text x="36" y="${96 + i * 66}" font-size="62" font-weight="800">${escape(l.trim())}</text>`).join('')
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 600 900">${scene(motif, hue + number * 14, hue + number * 31)}<g fill="#fff" font-family="sans-serif" style="paint-order:stroke" stroke="#0008" stroke-width="6">${text}<text x="36" y="862" font-size="30">${escape(author)}</text><text x="564" y="862" font-size="76" font-weight="800" text-anchor="end">${number}</text></g></svg>`
}

/** Planche en noir et blanc : quatre cases, décors du tome, une bulle. */
function plate(seed, hue, motif) {
  const boxes = [[30, 30, 540, 300], [30, 350, 260, 250], [310, 350, 260, 250], [30, 620, 540, 250]]
  const cells = boxes.map(([x, y, w, h], i) => `<svg x="${x}" y="${y}" width="${w}" height="${h}" viewBox="0 ${200 + i * 40} 600 ${(600 * h) / w}" preserveAspectRatio="xMidYMid slice"><g style="filter:grayscale(1) contrast(1.6)">${scene(motif, hue, seed * 13 + i).replace('id="g"', `id="g${i}"`).replace('url(#g)', `url(#g${i})`)}</g></svg><rect x="${x}" y="${y}" width="${w}" height="${h}" fill="none" stroke="#111" stroke-width="5"/>`).join('')
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 600 900"><rect width="600" height="900" fill="#fff"/>${cells}<ellipse cx="${150 + (seed % 3) * 110}" cy="95" rx="92" ry="42" fill="#fff" stroke="#111" stroke-width="4"/><text x="${150 + (seed % 3) * 110}" y="108" font-size="38" text-anchor="middle" font-family="sans-serif">…</text></svg>`
}

/** Archive ZIP sans compression (les images le sont déjà). */
function zip(files) {
  const parts = []
  const central = []
  let offset = 0
  for (const [name, data] of files) {
    const n = Buffer.from(name)
    const head = Buffer.alloc(30)
    head.writeUInt32LE(0x04034b50)
    head.writeUInt16LE(20, 4)
    head.writeUInt32LE(crc32(data), 14)
    head.writeUInt32LE(data.length, 18)
    head.writeUInt32LE(data.length, 22)
    head.writeUInt16LE(n.length, 26)
    const entry = Buffer.alloc(46)
    entry.writeUInt32LE(0x02014b50)
    entry.writeUInt16LE(20, 4)
    head.copy(entry, 6, 4, 30)
    entry.writeUInt32LE(offset, 42)
    central.push(entry, n)
    parts.push(head, n, data)
    offset += 30 + n.length + data.length
  }
  const directory = Buffer.concat(central)
  const end = Buffer.alloc(22)
  end.writeUInt32LE(0x06054b50)
  end.writeUInt16LE(files.length, 8)
  end.writeUInt16LE(files.length, 10)
  end.writeUInt32LE(directory.length, 12)
  end.writeUInt32LE(offset, 16)
  return Buffer.concat([...parts, directory, end])
}

// --- Bibliothèque, serveur, état -----------------------------------------------------------------

async function draw(page, svg) {
  await page.setContent(`<style>*{margin:0}svg{display:block}body>svg{width:600px;height:900px}</style>${svg}`)
  return page.screenshot({ type: 'jpeg', quality: 88 })
}

async function writeVolume(page, root, lang, series, number) {
  const [fr, en, author, genres, , count, hue, motif] = series
  const title = lang === 'fr' ? fr : en
  const info = `<?xml version="1.0"?><ComicInfo><Series>${escape(title)}</Series><Number>${number}</Number><Count>${count}</Count><Writer>${escape(author)}</Writer><Genre>${genres.join(', ')}</Genre><Year>2021</Year>${series === MANGA[0] ? `<Summary>${SUMMARY[lang]}</Summary>` : ''}</ComicInfo>`
  const files = [['ComicInfo.xml', Buffer.from(info)], ['000.jpg', await draw(page, cover(title, author, number, hue, motif))]]
  const plates = []
  for (let i = 0; i < 6; i++) plates.push(await draw(page, plate(hue + number * 7 + i, hue, motif)))
  for (let i = 1; i < 24; i++) files.push([`${String(i).padStart(3, '0')}.jpg`, plates[i % 6]])
  const path = `${root}/${title}/${title} T${String(number).padStart(2, '0')}.cbz`
  mkdirSync(dirname(path), { recursive: true })
  writeFileSync(path, zip(files))
  return path
}

async function screens(browser, lang) {
  const dir = `${DATA}/${lang}`
  const artist = await (await browser.newContext({ viewport: { width: 600, height: 900 } })).newPage()
  const names = lang === 'fr' ? ['Mangas', 'BD'] : ['Manga', 'Comics']
  const roots = [`${dir}/manga`, `${dir}/bd`]
  for (const [i, all] of [MANGA, COMICS].entries()) {
    for (const series of all) for (const number of series[4]) await writeVolume(artist, roots[i], lang, series, number)
  }
  // Un fichier coupé, pour la page Santé.
  writeFileSync(`${roots[1]}/${COMICS[2][lang === 'fr' ? 0 : 1]}/${COMICS[2][lang === 'fr' ? 0 : 1]} T04.cbz`, Buffer.from('PK\x03\x04'))

  const added = execFileSync(EXE, ['user', 'add', 'camille', '--admin', '--db', `${dir}/shiori.db`], { encoding: 'utf8' })
  const initial = /: (\S+)\s*$/m.exec(added.split('\n').find((l) => /provisoire/.test(l)) ?? '')?.[1]
  const server = spawn(EXE, ['serve', '--listen', '127.0.0.1:7881', '--db', `${dir}/shiori.db`, '--cache-dir', `${dir}/cache`], { stdio: 'ignore' })
  try {
    // Densité et largeur (600 px logiques) d'une tablette 8,7" de 800 px en portrait.
    const context = await browser.newContext({ baseURL: BASE, deviceScaleFactor: 4 / 3, locale: lang === 'fr' ? 'fr-FR' : 'en-GB', colorScheme: 'dark', viewport: { width: 1280, height: 800 }, reducedMotion: 'reduce' })
    const page = await context.newPage()
    const until = async (check) => {
      for (let i = 0; i < 480; i++) {
        if (await check().catch(() => false)) return
        await new Promise((done) => setTimeout(done, 250))
      }
      throw new Error('délai dépassé')
    }
    const api = async (method, path, data) => {
      const response = await page.request.fetch(`/api${path}`, { method, data })
      if (!response.ok()) throw new Error(`${method} ${path} : ${response.status()} ${await response.text()}`)
      return (await response.body()).length ? response.json() : null
    }
    await until(() => api('GET', '/health'))
    await api('POST', '/auth/login', { username: 'camille', password: initial })
    await api('POST', '/me/password', { current: initial, new: PASSWORD })
    await api('PUT', '/settings', { language: lang, metadata_online: false })

    const scan = async (id) => {
      await api('POST', '/admin/scans', { library_id: id })
      await until(async () => (await page.request.get('/api/admin/scans/current')).status() === 204)
    }
    const libraries = []
    for (const [i, kind] of ['manga', 'comics'].entries()) libraries.push((await api('POST', '/libraries', { name: names[i], root: roots[i], kind })).id)
    for (const id of libraries) await scan(id)

    const all = await api('GET', '/series')
    const id = (series) => all.find((s) => s.name === series[lang === 'fr' ? 0 : 1]).id
    const read = async (series, volume, ordinal) => {
      const v = (await api('GET', `/series/${id(series)}`)).volumes[volume]
      const pages = await api('GET', `/volumes/${v.volume_id}/pages`)
      await api('PUT', `/volumes/${v.volume_id}/progress`, { page_id: pages.at(ordinal).id })
      return v.volume_id
    }
    await read(MANGA[7], 0, -1)
    await read(MANGA[7], 1, -1)
    await read(COMICS[0], 0, 15)
    await read(MANGA[4], 0, 9)
    await read(MANGA[0], 0, -1)
    const reading = await read(MANGA[0], 1, 6)
    await api('PATCH', `/series/${id(MANGA[1])}`, { publication_status: 'completed' })
    for (const s of [MANGA[2], MANGA[8], COMICS[1]]) await api('PUT', `/series/${id(s)}/to-read`)
    // Une série suivie, puis un tome de plus : « Nouveautés ».
    await api('PUT', `/series/${id(MANGA[5])}/follow`)
    await writeVolume(artist, roots[0], lang, MANGA[5], 6)
    await scan(libraries[0])
    let shared
    for (const [name, members] of [[lang === 'fr' ? 'À lire en famille' : 'Family reads', [COMICS[0], COMICS[2], MANGA[8], MANGA[5], MANGA[4]]], ['Science-fiction', [MANGA[2], MANGA[3], MANGA[9]]]]) {
      const { id: collection } = await api('POST', '/collections', { name })
      shared ??= collection
      for (const s of members) await api('PUT', `/collections/${collection}/series/${id(s)}`)
    }

    const label = (fr, en) => (lang === 'fr' ? fr : en)
    const main = page.getByRole('main')
    const shot = async (name) => {
      // Toutes les images visibles sont affichées (le binaire de debug encode lentement).
      await page.waitForLoadState('networkidle')
      await page.waitForFunction(() => [...document.images].every((i) => i.loading === 'lazy' && i.getBoundingClientRect().top > innerHeight ? true : i.complete && i.naturalWidth > 0), null, { timeout: 120_000 })
      await page.waitForTimeout(400)
      // Les chemins montrés ne disent rien de la machine : `/manga`, comme dans Docker.
      await page.evaluate((root) => {
        const texts = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT)
        while (texts.nextNode()) texts.currentNode.data = texts.currentNode.data.replaceAll(root, '')
      }, dir)
      await page.screenshot({ path: at(`../../docs/public/screens/${lang}/ecran_${name}.jpg`), type: 'jpeg', quality: 85 })
    }
    const open = async (path, width, height) => {
      await page.setViewportSize({ width, height })
      await page.goto(path)
    }

    await open('/', 1280, 1000)
    await shot('accueil')
    await open('/series', 1280, 800)
    await shot('series')
    await open(`/series/${id(MANGA[0])}`, 1280, 800)
    await shot('serie')
    await open(`/series/${id(MANGA[1])}`, 1280, 760)
    await shot('incomplete')
    await open(`/collections/${shared}`, 1280, 640)
    await shot('collection')
    await open('/admin', 600, 960)
    await shot('admin_bibliotheques')
    await open('/admin/scans', 600, 960)
    await shot('scans')
    await open('/admin/health', 600, 960)
    await shot('sante')
    await open('/account', 600, 960)
    await shot('compte')

    await open('/admin/users', 600, 600)
    await page.getByRole('button', { name: label('Inviter', 'Invite'), exact: true }).click()
    await page.getByRole('dialog').getByRole('button', { name: label('Créer le lien', 'Create link') }).click()
    // Adresse d'exemple à la place du lien : celui de l'instance jetable n'a pas de sens ici.
    await page.getByRole('dialog').locator('code').evaluate((code) => (code.textContent = `https://shiori.example/invite/${'4f1c9a'.repeat(10)}4f1c`))
    await shot('invitation')

    await page.evaluate(() => navigator.serviceWorker.ready)
    await open(`/series/${id(MANGA[2])}`, 600, 960)
    await main.getByRole('region', { name: label('Tomes', 'Volumes') }).getByRole('button', { name: label(/^Actions pour /, /^Actions for /) }).first().click()
    await page.getByRole('menuitem', { name: label('Télécharger pour lire hors ligne', 'Download to read offline') }).click()
    await main.getByText(label('Téléchargé', 'Downloaded'), { exact: true }).waitFor({ timeout: 180_000 })
    await open('/downloads', 600, 400)
    await shot('telecharges')

    await open(`/read/${reading}`, 600, 960)
    await page.locator('main img').first().waitFor()
    await page.keyboard.press('Tab')
    await shot('lecteur')
    await page.getByRole('button', { name: label('Affichage', 'Display') }).click()
    await shot('lecteur_affichage')
    await context.close()
  } finally {
    server.kill()
    await new Promise((done) => server.once('exit', done))
  }
}

rmSync(DATA, { recursive: true, force: true })
mkdirSync(DATA, { recursive: true })
execFileSync('cargo', ['build', '-q', '-p', 'shiori'], { cwd: at('../../backend'), stdio: 'inherit' })
const browser = await chromium.launch()
try {
  for (const lang of ['fr', 'en']) await screens(browser, lang)
} finally {
  await browser.close()
  rmSync(DATA, { recursive: true, force: true })
}
