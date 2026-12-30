// Tomes téléchargés pour lire hors ligne (lot 6.5b), sur demande seulement. Tout passe par le
// cache `OFFLINE_CACHE`, que le service worker (`public/sw.js`) sert quand le réseau manque et ne
// vide jamais seul : les réponses JSON que lit le lecteur, puis chaque page à la taille qu'il
// demanderait sur cet écran, en portrait. Page par page : aucune requête au-delà de quelques Mo
// (reverse proxy et Cloudflare limitent la taille d'une requête), jamais une archive entière.
import { useSyncExternalStore } from 'react'
import { toast } from 'sonner'
import { ApiError } from '@/api/client'
import type { PageInfo } from '@/api/types'
import { type VolumeName, volumeLabel } from '@/browse/labels'
import i18n from '@/i18n'
import { errorText } from '@/i18n/errors'
import { pageUrl } from '@/reader/controls'
import { deviceUser } from './progress'

/** Même nom que dans `public/sw.js`. */
export const OFFLINE_CACHE = 'shiori-offline-v1'
const INDEX = 'shiori.downloads'
/** File d'attente, gardée pour reprendre après une fermeture de l'application. */
const QUEUE = 'shiori.downloadQueue'
/** Pages demandées en même temps : assez pour remplir la ligne, sans accaparer le serveur. */
const PARALLEL = 3
/** Nouvel essai d'une file en pause quand le réseau semble là mais que le serveur ne répond pas. */
const RETRY_MS = 30_000
/** Attente la plus longue d'un nouveau service worker avant un tome. */
const WORKER_MS = 10_000

export interface Download {
  volumeId: string
  seriesId: number
  series: string
  /** Nom du tome au moment du téléchargement : celui des tomes gardés avant `volume`. */
  label: string
  /** De quoi le nommer dans la langue affichée, même si elle a changé depuis. */
  volume?: VolumeName
  pages: number
  bytes: number
  /** Compte qui l'a téléchargé : un autre compte de l'appareil ne le voit pas. Absent : téléchargé
   * avant cette version, montré à tous. */
  userId?: number
}

export type Request = Pick<Download, 'volumeId' | 'seriesId' | 'series' | 'label' | 'volume'>

/** Nom d'un tome téléchargé ou en attente, dans la langue affichée. */
export function downloadLabel(d: Pick<Download, 'label' | 'volume'>, t = i18n.t, language = i18n.language): string {
  return d.volume ? volumeLabel(d.volume, t, language) : d.label
}

export interface Job extends Request {
  done: number
  total: number
}

interface State {
  downloads: Download[]
  /** File d'attente ; la première est en cours. */
  queue: Job[]
}

let state: State = { downloads: readIndex(), queue: [] }
let running: AbortController | null = null
/** File en pause après une coupure : un seul message, pas un à chaque nouvel essai. */
let paused = false
/** Change à chaque remise à zéro de test : une ancienne boucle de téléchargement s'arrête. */
let generation = 0
const listeners = new Set<() => void>()

function readList<T>(key: string): T[] {
  try {
    const saved = JSON.parse(localStorage.getItem(key) ?? '[]')
    return Array.isArray(saved) ? saved : []
  } catch {
    return []
  }
}

function readIndex(): Download[] {
  return readList(INDEX)
}

function save(key: string, value: unknown) {
  try {
    localStorage.setItem(key, JSON.stringify(value))
  } catch {
    // Stockage refusé : les tomes restent dans le cache, seule la liste sera perdue.
  }
}

function update(next: Partial<State>) {
  state = { ...state, ...next }
  if (next.downloads) save(INDEX, state.downloads)
  if (next.queue) save(QUEUE, state.queue.map(({ done: _d, total: _t, ...request }) => request))
  for (const listener of listeners) listener()
}

/** Au lancement : efface ce qu'un téléchargement interrompu (application fermée) a laissé, puis
 * reprend la file là où elle en était, au retour du réseau s'il manque (sinon chaque tome
 * échouerait aussitôt et sortirait de la file). */
export async function resumeDownloads() {
  // Après une mise à jour, le code du lecteur a changé de nom : repris ici, sinon les tomes déjà
  // téléchargés ne s'ouvriraient plus sans réseau.
  if (state.downloads.length > 0) import('@/reader/Reader').catch(() => {})
  const known = new Set(state.downloads.map((d) => d.volumeId))
  const cache = await caches.open(OFFLINE_CACHE)
  for (const key of await cache.keys()) {
    const volume = /^\/api\/volumes\/([^/]+)\/pages$/.exec(new URL(key.url).pathname)?.[1]
    if (volume && !known.has(volume)) await deleteVolume(volume)
  }
  const resume = () => enqueue(readList<Request>(QUEUE))
  if (navigator.onLine) resume()
  else addEventListener('online', resume, { once: true })
}

/** Un tome téléchargé ne se lit sans réseau que si le service worker contrôle la page : lui seul
 * sert le cache hors ligne. Sans lui (PWA installée depuis un autre navigateur ou à une autre
 * adresse, version de développement), le téléchargement réussirait pour rien. */
export function offlineReady(): boolean {
  return 'caches' in window && Boolean(navigator.serviceWorker?.controller)
}

function onControllerChange(onChange: () => void) {
  navigator.serviceWorker?.addEventListener('controllerchange', onChange)
  return () => navigator.serviceWorker?.removeEventListener('controllerchange', onChange)
}

/** `offlineReady`, suivi en direct (le service worker prend la main après l'installation). */
export function useOfflineReady(): boolean {
  return useSyncExternalStore(onControllerChange, offlineReady)
}

/** Téléchargé par le compte connecté (ou avant que les téléchargements notent leur compte). */
const mine = (d: Download) => d.userId === undefined || d.userId === deviceUser()

// shortcut: seule la liste est filtrée ; hors ligne, le service worker sert quand même un tome d'un autre compte à qui connaît son adresse. Filtrer dans le service worker si l'appareil est partagé avec des comptes aux bibliothèques restreintes.
let shown: { from: State; user: number | null; value: State } | null = null

/** Tomes téléchargés du compte connecté et file d'attente, suivis en direct. */
export function useOffline(): State {
  return useSyncExternalStore(
    (onChange) => {
      listeners.add(onChange)
      return () => listeners.delete(onChange)
    },
    () => {
      // Même objet tant que rien ne change : `useSyncExternalStore` l'exige.
      const user = deviceUser()
      if (shown?.from !== state || shown.user !== user) {
        shown = { from: state, user, value: { ...state, downloads: state.downloads.filter(mine) } }
      }
      return shown.value
    },
  )
}

/** Ajoute des tomes à la file (ceux déjà téléchargés ou en attente sont ignorés). */
export function enqueue(requests: Request[]) {
  const known = new Set([...state.downloads.filter(mine), ...state.queue].map((d) => d.volumeId))
  const fresh = requests.filter((r) => !known.has(r.volumeId)).map((r) => ({ ...r, done: 0, total: 0 }))
  if (fresh.length === 0) return
  if (!offlineReady()) {
    toast.error(i18n.t('offline.unavailable'), { description: i18n.t('offline.unavailableHelp') })
    return
  }
  update({ queue: [...state.queue, ...fresh] })
  // Le navigateur pourrait sinon vider le stockage de lui-même quand la place manque.
  void navigator.storage?.persist?.()
  // Le code du lecteur se charge à la demande : chargé maintenant, le service worker le garde, et
  // le tome s'ouvrira hors ligne même si le lecteur n'a jamais servi avec cette version.
  void import('@/reader/Reader')
  if (!running) void run()
}

/** Retire un tome de la file, ou arrête son téléchargement en cours (rien n'en reste). */
export function cancel(volumeId: string) {
  if (state.queue[0]?.volumeId === volumeId && running) running.abort()
  else update({ queue: state.queue.filter((j) => j.volumeId !== volumeId) })
}

/** Retire un tome des téléchargements du compte ; ses pages restent tant qu'un autre compte de
 * l'appareil l'a aussi téléchargé (le cache est commun). */
export async function remove(volumeId: string) {
  const rest = state.downloads.filter((d) => !(d.volumeId === volumeId && mine(d)))
  if (!rest.some((d) => d.volumeId === volumeId)) await deleteVolume(volumeId)
  update({ downloads: rest })
}

async function run() {
  const mine = generation
  while (state.queue.length > 0 && mine === generation) {
    const job = state.queue[0]
    running = new AbortController()
    try {
      const { pages, bytes } = await download(job, running.signal)
      paused = false
      const { done: _done, total: _total, ...request } = job
      update({ downloads: [...state.downloads, { ...request, pages, bytes, userId: deviceUser() ?? undefined }] })
    } catch (error) {
      // Les pages sont communes aux comptes : celles d'un tome qu'un autre compte garde restent.
      if (!state.downloads.some((d) => d.volumeId === job.volumeId)) await deleteVolume(job.volumeId)
      const network = error instanceof ApiError && error.code === 'network'
      if (!running.signal.aborted && !(network && paused)) {
        const title = network ? 'offline.paused' : 'offline.failed'
        toast.error(i18n.t(title, { label: downloadLabel(job) }), { description: errorText(error as Error, i18n.t) })
      }
      // Réseau coupé : la file reste et reprend au retour du réseau, au lieu que chaque tome
      // échoue à son tour et en sorte. Serveur redémarré, téléphone toujours en ligne : pas
      // d'événement `online`, d'où le nouvel essai au bout de 30 s.
      if (network && !running.signal.aborted && mine === generation) {
        running = null
        paused = true
        const retry = () => void (!running && mine === generation && run())
        addEventListener('online', retry, { once: true })
        setTimeout(retry, RETRY_MS)
        return
      }
    }
    if (mine !== generation) return
    running = null
    update({ queue: state.queue.filter((j) => j.volumeId !== job.volumeId) })
  }
}

/** Écran en portrait (le lecteur demande les plus grandes pages dans ce sens). */
function portrait() {
  const [width, height] = [screen.width, screen.height].sort((a, b) => a - b)
  return { width, height }
}

/** Met le service worker à jour avant un tome. Chrome repousse cette mise à jour tant que des
 * requêtes passent, donc pendant tout un téléchargement : l'application fermée ensuite resterait
 * hors ligne avec l'ancien. Sans réponse en 10 s, le téléchargement part quand même. */
async function updateWorker() {
  const registration = await navigator.serviceWorker?.getRegistration?.()
  if (!registration) return
  const activated = async () => {
    await registration.update()
    const next = registration.installing ?? registration.waiting
    if (!next) return
    await new Promise<void>((resolve) => {
      const check = () => {
        if (next.state === 'activated' || next.state === 'redundant') resolve()
      }
      next.addEventListener('statechange', check)
      check()
    })
  }
  await Promise.race([activated().catch(() => {}), new Promise((resolve) => setTimeout(resolve, WORKER_MS))])
}

async function download(job: Job, signal: AbortSignal) {
  await updateWorker()
  const cache = await caches.open(OFFLINE_CACHE)
  const keep = async (url: string) => {
    // `no-store` : le service worker ne la garde pas une seconde fois dans le cache de lecture.
    const response = await fetch(url, { signal, cache: 'no-store' }).catch((error: Error) => {
      if (signal.aborted) throw error
      throw new ApiError(0, 'network', 'serveur injoignable')
    })
    // Une page qui échoue fait échouer le tome : jamais un tome à moitié présenté comme complet.
    if (!response.ok) {
      const body = await response.json().catch(() => ({}))
      throw new ApiError(response.status, body.code ?? 'internal', body.message ?? `HTTP ${response.status}`)
    }
    await cache.put(url, response.clone())
    return response
  }
  for (const url of ['/api/settings', `/api/series/${job.seriesId}`, `/api/volumes/${job.volumeId}`]) await keep(url)
  const pages: PageInfo[] = await (await keep(`/api/volumes/${job.volumeId}/pages`)).json()
  // Une page cassée n'a rien à télécharger : le lecteur l'affichera en erreur, comme en ligne.
  const readable = pages.filter((p) => p.status === 'ok')
  const view = portrait()
  let next = 0
  let bytes = 0
  const progress = (done: number) =>
    update({ queue: state.queue.map((j) => (j.volumeId === job.volumeId ? { ...j, done, total: readable.length } : j)) })
  progress(0)
  let done = 0
  const failures: unknown[] = []
  const worker = async () => {
    while (next < readable.length && failures.length === 0) {
      try {
        const response = await keep(pageUrl(readable[next++], view))
        // Taille lue avant l'ajout : `bytes += await …` lirait `bytes` avant l'attente et perdrait
        // les pages finies entre-temps par les autres requêtes.
        const size = (await response.blob()).size
        bytes += size
        progress(++done)
      } catch (error) {
        failures.push(error)
      }
    }
  }
  // Toutes les requêtes finies avant d'effacer le tome : une page encore en route arriverait dans
  // le cache après le ménage et n'en sortirait plus.
  await Promise.all(Array.from({ length: PARALLEL }, worker))
  if (failures.length > 0) throw failures[0]
  return { pages: readable.length, bytes }
}

/** Efface les pages d'un tome et ses fiches ; celle de la série part avec son dernier tome. */
async function deleteVolume(volumeId: string) {
  const cache = await caches.open(OFFLINE_CACHE)
  const listing = await cache.match(`/api/volumes/${volumeId}/pages`)
  const ids = new Set(listing ? ((await listing.json()) as PageInfo[]).map((p) => p.id) : [])
  for (const key of await cache.keys()) {
    const page = /^\/api\/pages\/([^/]+)\/image$/.exec(new URL(key.url).pathname)?.[1]
    if (page && ids.has(decodeURIComponent(page))) await cache.delete(key)
  }
  await cache.delete(`/api/volumes/${volumeId}/pages`)
  await cache.delete(`/api/volumes/${volumeId}`)
  const seriesId = state.downloads.find((d) => d.volumeId === volumeId)?.seriesId
  const others = state.downloads.some((d) => d.seriesId === seriesId && d.volumeId !== volumeId)
  if (seriesId !== undefined && !others) await cache.delete(`/api/series/${seriesId}`)
}

/** Pour les tests : repart d'un état vide. */
export function resetForTests() {
  generation++
  running?.abort()
  running = null
  paused = false
  state = { downloads: readIndex(), queue: [] }
  shown = null
  listeners.clear()
}
