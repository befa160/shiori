// Service worker de Shiori (lot 6.5a) : lecture en streaming plus rapide et tolérante aux
// coupures, sans rien télécharger d'avance.
// - pages et couvertures : adresses immuables (principe 2), gardées dans un cache borné ;
// - fichiers `assets/` : nommés d'après leur contenu (Vite), gardés tels quels ;
// - navigation : la réponse du serveur telle quelle (redirection d'un reverse proxy comprise) ;
//   si le réseau échoue ou traîne, la dernière interface reçue (sans copie, on attend le serveur).
//   `navigator.onLine` ne suffit pas : un téléphone qui capte mal ou sans données se croit en ligne ;
// - le reste de l'API (progression, réglages, listes) : toujours le serveur ; sans réseau, la
//   copie d'un tome téléchargé s'il y en a une (lot 6.5b, `src/offline/downloads.ts`), sinon
//   l'échec, qui fait passer l'interface hors ligne.
// Seules les réponses 200 sont gardées : une page en erreur reste une erreur (principe 4).

const IMAGES = 'shiori-images-v1'
const SHELL = 'shiori-shell-v1'
// Tomes téléchargés à la demande : écrit par l'interface, jamais vidé ici.
const OFFLINE = 'shiori-offline-v1'
// shortcut: bornes en nombre d'entrées (pages de 100 à 500 Ko : 50 à 250 Mo en général, jusqu'à
// 1 Go avec un tome aux originales lourdes, servies telles quelles si elles sont plus étroites que
// l'écran) ; passer à une borne en octets si un appareil manque de place.
const MAX_IMAGES = 500
const MAX_ASSETS = 60
// Antenne sans débit : les requêtes ne ratent pas, elles attendent. `index.html` (petit, statique)
// sans réponse dans ce délai : le réseau est mis en doute et l'interface gardée s'ouvre. Un
// serveur seulement lent (connexions prises par des images, scan) répond un peu après : le doute
// est levé dès sa réponse.
const NAVIGATION_TIMEOUT_MS = 4000
// Pendant le doute, l'API sert la copie d'un tome téléchargé tout de suite, sinon essaie le réseau
// ce temps-là au plus. Hors doute, une requête qui a une copie attend aussi ce temps-là au plus
// (réseau mort une fois l'interface ouverte) et, sans réponse, met le réseau en doute ; une
// requête sans copie n'a pas de délai : une recherche de métadonnées peut être longue.
const DOUBT_API_TIMEOUT_MS = 2000
const DOUBT_MS = 20000
let doubtUntil = 0

// L'interface est gardée dès l'installation : sans copie, une PWA ouverte une seule fois puis fermée
// par le téléphone ne se rouvrirait pas sans réseau. Un échec annule l'installation (le navigateur
// la retente à la visite suivante) ; d'ici là, le téléchargement d'un tome est refusé.
self.addEventListener('install', (event) => event.waitUntil(saveShell().then(() => self.skipWaiting())))
self.addEventListener('activate', (event) => event.waitUntil(self.clients.claim()))

self.addEventListener('fetch', (event) => {
  const request = event.request
  if (request.method !== 'GET') return
  const url = new URL(request.url)
  if (url.origin !== self.location.origin) return
  if (/^\/api\/(pages\/[^/]+\/image|covers\/[^/]+)$/.test(url.pathname)) {
    event.respondWith(image(request))
  } else if (url.pathname.startsWith('/api/')) {
    event.respondWith(api(request))
  } else if (url.pathname.startsWith('/assets/')) {
    event.respondWith(cacheFirst(request, SHELL, MAX_ASSETS))
  } else if (request.mode === 'navigate') {
    if (self.navigator.onLine) event.waitUntil(saveShell().catch(() => {})) // échec : la copie précédente reste
    event.respondWith(navigate(request))
  }
})

/** Page déjà vue ou téléchargée, sinon le réseau ; sans réseau, la même page dans une autre
 * taille (l'écran a tourné, double page) : toujours la bonne page, jamais une autre. Un réseau qui
 * ne répond pas a le même délai que l'API, sans être mis en doute : un rendu peut être long. */
async function image(request) {
  // Téléchargement d'un tome (`no-store`) : il garde lui-même ses pages, pas en double ici.
  if (request.cache === 'no-store') return fetch(request)
  const offline = await caches.open(OFFLINE)
  const kept = await offline.match(request)
  if (kept) return kept
  const other = await offline.match(request, { ignoreSearch: true })
  if (other && Date.now() < doubtUntil) return other
  try {
    const page = cacheFirst(request, IMAGES, MAX_IMAGES)
    return await (other ? within(page, DOUBT_API_TIMEOUT_MS) : page)
  } catch (error) {
    const any = other ?? (await caches.match(request, { ignoreSearch: true }))
    if (any) return any
    throw error
  }
}

async function cacheFirst(request, name, max) {
  const cache = await caches.open(name)
  const cached = await cache.match(request)
  if (cached) return cached
  const response = await fetch(request)
  if (response.status === 200) {
    try {
      await cache.put(request, response.clone())
      await trim(cache, max)
    } catch {
      // Stockage plein : la page reçue s'affiche quand même, elle ne sera seulement pas gardée.
    }
  }
  return response
}

/** Copie de l'interface (`index.html`, la même pour toutes les routes), gardée pour hors ligne.
 * Ses fichiers d'abord : jamais une page gardée sans le code qu'elle charge. */
async function saveShell() {
  const response = await fetch('/', { cache: 'no-cache' })
  // Une réponse redirigée est la page de connexion d'un reverse proxy, pas l'interface.
  if (response.status !== 200 || response.redirected) throw new Error('interface indisponible')
  const shell = await caches.open(SHELL)
  for (const [path] of (await response.clone().text()).matchAll(/\/assets\/[^"]+/g)) {
    if (!(await shell.match(path))) await shell.add(path)
  }
  await shell.put('/', response)
}

async function api(request) {
  const kept = await (await caches.open(OFFLINE)).match(request)
  const doubt = Date.now() < doubtUntil
  if (doubt && kept) return kept
  const network = fetch(request)
  if (!doubt && !kept) return network
  // Le serveur a répondu (même tard) : le réseau marche, plus de doute.
  network.then(
    () => {
      doubtUntil = 0
    },
    () => {},
  )
  try {
    return await within(network, DOUBT_API_TIMEOUT_MS)
  } catch (error) {
    if (error.message === 'timeout') doubtUntil = Date.now() + DOUBT_MS
    if (kept) return kept
    throw error
  }
}

async function navigate(request) {
  const network = fetch(request)
  // Le serveur a répondu (même tard) : le réseau marche, plus de doute.
  let answered = false
  network.then(
    () => {
      answered = true
      doubtUntil = 0
    },
    () => {},
  )
  try {
    return await within(network, NAVIGATION_TIMEOUT_MS)
  } catch (error) {
    const shell = await (await caches.open(SHELL)).match('/')
    if (!shell) return network
    if (error.message === 'timeout' && !answered) doubtUntil = Date.now() + DOUBT_MS
    return shell
  }
}

/** `promise`, ou un échec `timeout` s'il n'aboutit pas dans le délai. */
async function within(promise, ms) {
  let timer
  try {
    return await Promise.race([
      promise,
      new Promise((_, reject) => {
        timer = setTimeout(() => reject(new Error('timeout')), ms)
      }),
    ])
  } finally {
    clearTimeout(timer)
  }
}

/** Les plus anciennes entrées partent d'abord (ordre d'insertion du cache). */
async function trim(cache, max) {
  const keys = await cache.keys()
  for (const key of keys.slice(0, Math.max(0, keys.length - max))) await cache.delete(key)
}
