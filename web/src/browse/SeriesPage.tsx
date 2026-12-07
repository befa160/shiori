import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Bell, BellRing, BookmarkCheck, BookmarkPlus, Download, Layers, EllipsisVertical, Pencil, Play, ScanSearch, type LucideIcon } from 'lucide-react'
import { useEffect, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { Link, useLocation } from 'react-router'
import { toast } from 'sonner'
import { api } from '@/api/client'
import { useLibraries, useSeries, useVolume } from '@/api/queries'
import type { SeriesDetail, SeriesVolume } from '@/api/types'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger } from '@/components/ui/dropdown-menu'
import { Progress } from '@/components/ui/progress'
import { issueText, toastFailure } from '@/i18n/errors'
import { Cover, CoverCard, CoverGrid } from '@/library/Covers'
import { cancel, enqueue, remove, useOffline } from '@/offline/downloads'
import { volumeLabel, volumeTitle } from './labels'
import { BackLink, QueryState } from './Parts'
import { useIsAdmin } from '@/auth/session'
import { IdentifyDialog } from './IdentifyDialog'
import { SeriesReadMenu } from './SeriesReadMenu'
import { LISTS } from './series'
import { EditSeriesDialog, SeriesAbout } from './SeriesMetadata'
import { EditVolumeDialog } from './EditVolumeDialog'
import { SeriesBookmarks } from './SeriesBookmarks'
import { SeriesCollectionsDialog } from '@/collections/Collections'

export function SeriesPage({ id }: { id: number }) {
  const { t } = useTranslation()
  const series = useSeries(id)
  const name = series.data?.name ?? t('series.fallbackName')
  // Retour vers la bibliothèque de la série, nommée (souvent déjà en cache) ; l'accueil sinon.
  const libraryId = series.data?.library_id
  const libraryName = useLibraries().data?.find((l) => l.id === libraryId)?.name ?? t('library.fallbackName')
  // Lien vers un tome (`#volume-…`, depuis les journaux de scan) : React Router ne fait pas défiler
  // jusqu'à l'ancre ; on y va une fois les tomes affichés, et le focus suit pour le clavier.
  const { hash } = useLocation()
  const loaded = series.data !== undefined
  useEffect(() => {
    if (!loaded || !hash) return
    const target = document.getElementById(decodeURIComponent(hash.slice(1)))
    target?.scrollIntoView?.({ block: 'center' })
    target?.querySelector('a')?.focus({ preventScroll: true })
  }, [loaded, hash])
  return (
    <section className="space-y-6">
      <title>{`${name} · Shiori`}</title>
      <BackLink
        to={libraryId === undefined ? '/' : `/libraries/${libraryId}`}
        label={libraryId === undefined ? t('home.title') : libraryName}
      />
      <QueryState query={series} isEmpty={() => false} empty={null} notFound={t('series.notFound')}>
        {(s) => (
          <>
            <SeriesHeader series={s} />
            <SeriesBookmarks series={s} />
            <section aria-labelledby="series-volumes" className="space-y-3">
              <h2 id="series-volumes" className="text-lg font-semibold">
                {t('series.volumes')}
              </h2>
              {s.volumes.length === 0 ? (
                <p className="rounded-md bg-card p-4 text-muted-foreground">{t('series.empty')}</p>
              ) : (
                <CoverGrid>
                  {s.volumes.map((v, i) => (
                    // Ancre : les journaux de scan mènent directement au tome (`#volume-…`).
                    <li key={v.volume_id} id={`volume-${v.volume_id}`} className="scroll-mt-6">
                      <VolumeCard volume={v} series={s} eager={i < 12} />
                    </li>
                  ))}
                </CoverGrid>
              )}
            </section>
          </>
        )}
      </QueryState>
    </section>
  )
}

function SeriesHeader({ series }: { series: SeriesDetail }) {
  const { t, i18n } = useTranslation()
  const total = series.volumes.length
  const read = series.volumes.filter((v) => v.progress?.finished).length
  // Avancement en pages, calculé par le serveur (même règle que la liste des séries).
  const ratio = series.pages_read / Math.max(series.page_count, 1)
  const resume = series.volumes.find((v) => v.volume_id === series.resume_volume_id)
  const cover = series.metadata.cover_page_id ?? series.volumes[0]?.cover_page_id ?? null
  const authors = series.metadata.authors.map((a) => a.name).join(', ')
  const [editing, setEditing] = useState(false)
  const [identifying, setIdentifying] = useState(false)
  const [collecting, setCollecting] = useState(false)
  // Fiche commune à tous les comptes : seul l'administrateur la modifie (Q50).
  const admin = useIsAdmin()
  // « Identifier » n'a de sens que si le réseau est autorisé (Administration).
  const online = useQuery({ queryKey: ['settings'], queryFn: ({ signal }) => api.settings({ signal }) }).data?.metadata_online
  return (
    <div className="flex flex-col gap-6 sm:flex-row">
      <div className="relative aspect-[2/3] w-36 shrink-0 self-start overflow-hidden rounded-md bg-card sm:w-48">
        <Cover
          key={series.metadata.cover_image_id ?? cover}
          pageId={cover}
          imageId={series.metadata.cover_image_id}
          libraryId={series.library_id}
          title={series.name}
          author={authors}
          eager
        />
      </div>
      <div className="min-w-0 flex-1 space-y-4">
        <h1 title={series.name} className="line-clamp-3 text-2xl font-semibold break-words">
          {series.name}
        </h1>
        {total > 0 && (
          <div className="max-w-sm space-y-2">
            <p className="text-sm text-muted-foreground">
              {t('counts.volumes', { count: total })} · {t('library.readCount', { count: read, total })} ·{' '}
              {t('library.percent', { percent: ratio })}
            </p>
            <Progress aria-label={t('library.percentRead', { percent: ratio })} value={ratio * 100} className="h-1" />
          </div>
        )}
        <div className="flex flex-wrap gap-2">
          {resume && (
            <Button asChild size="lg">
              <Link to={`/read/${resume.volume_id}`}>
                <Play aria-hidden className="fill-current" />
                {t(resumeAction(resume, read === total), { label: volumeLabel(resume, t, i18n.language) })}
              </Link>
            </Button>
          )}
          <SeriesToggle
            series={series}
            field="followed"
            label={t('series.follow')}
            icons={[Bell, BellRing]}
            send={api.follow}
            messages={[t('series.followed'), t('series.unfollowed'), t('series.followFailed')]}
            refresh={['new']}
          />
          {/* Une série commencée quitte « À lire » (Q74) : on ne propose pas de l'y mettre. */}
          {(series.to_read || !series.volumes.some((v) => v.progress)) && (
            <SeriesToggle
              series={series}
              field="to_read"
              label={t('series.toRead')}
              icons={[BookmarkPlus, BookmarkCheck]}
              send={api.toRead}
              messages={[t('series.toReadAdded'), t('series.toReadRemoved'), t('series.toReadFailed')]}
              refresh={['series']}
            />
          )}
          {admin && (
            <Button size="lg" variant="secondary" onClick={() => setEditing(true)}>
              <Pencil aria-hidden />
              {t('series.edit')}
            </Button>
          )}
          <DownloadSeries series={series} />
          {admin && online && (
            <Button size="lg" variant="secondary" onClick={() => setIdentifying(true)}>
              <ScanSearch aria-hidden />
              {t('series.identify')}
            </Button>
          )}
          {total > 0 && (
            <SeriesReadMenu
              id={series.id}
              name={series.name}
              // Comme le serveur : un tome sans page (illisible) ne retient pas la série.
              status={
                read >= series.volumes.filter((v) => v.page_count > 0).length
                  ? 'read'
                  : series.volumes.some((v) => v.progress)
                    ? 'in_progress'
                    : 'unread'
              }
              volumes={total}
              extra={
                admin && <DropdownMenuItem onSelect={() => setCollecting(true)}>{t('collections.manage')}</DropdownMenuItem>
              }
            />
          )}
        </div>
        {series.collections.length > 0 && (
          <ul aria-label={t('collections.title')} className="flex flex-wrap gap-x-2 gap-y-3">
            {series.collections.map((c) => (
              <li key={c.id} className="max-w-full">
                {/* Comme les puces des tags : 32 px, zone tactile de 44 px. */}
                <Link
                  to={`/collections/${c.id}`}
                  className="relative flex h-8 max-w-full items-center gap-1.5 rounded-full bg-card px-3 text-sm after:absolute after:inset-x-0 after:-inset-y-1.5 hover:bg-accent"
                >
                  <Layers aria-hidden className="size-3.5 shrink-0 text-muted-foreground" />
                  <span className="truncate">{c.name}</span>
                </Link>
              </li>
            ))}
          </ul>
        )}
        <SeriesAbout series={series} />
        <Dialog open={editing} onOpenChange={setEditing}>
          {editing && <EditSeriesDialog series={series} onDone={() => setEditing(false)} />}
        </Dialog>
        <Dialog open={collecting} onOpenChange={setCollecting}>
          {collecting && <SeriesCollectionsDialog series={series} />}
        </Dialog>
        <Dialog open={identifying} onOpenChange={setIdentifying}>
          {identifying && <IdentifyDialog series={series} />}
        </Dialog>
      </div>
    </div>
  )
}

/** Bouton à bascule d'une liste personnelle (« Suivre », « À lire ») : libellé fixe, l'état se lit
 * à l'icône et à `aria-pressed` ; un message confirme. Textes déjà traduits. */
function SeriesToggle({
  series,
  field,
  label,
  icons: [Off, On],
  send,
  messages: [added, removed, failed],
  refresh,
}: {
  series: SeriesDetail
  field: 'followed' | 'to_read'
  label: string
  icons: [LucideIcon, LucideIcon]
  send: (id: number, on: boolean) => Promise<unknown>
  messages: [string, string, string]
  refresh: string[]
}) {
  const { t } = useTranslation()
  const queryClient = useQueryClient()
  const on = series[field]
  const toggle = useMutation({
    mutationFn: (next: boolean) => send(series.id, next),
    onSuccess: (_, next) => {
      queryClient.setQueryData<SeriesDetail>(['series', series.id], (old) => old && { ...old, [field]: next })
      void queryClient.invalidateQueries({ queryKey: refresh, exact: true })
      toast.success(next ? added : removed)
    },
    onError: toastFailure(failed, t),
  })
  const Icon = on ? On : Off
  return (
    <Button size="lg" variant="secondary" aria-pressed={on} disabled={toggle.isPending} onClick={() => toggle.mutate(!on)}>
      <Icon aria-hidden className={on ? 'text-primary' : undefined} />
      {label}
    </Button>
  )
}

/** Libellé du bouton principal : reprendre là où l'on s'est arrêté, relire, ou lire. */
function resumeAction(volume: SeriesVolume, allRead: boolean) {
  const p = volume.progress
  if (p && p.ordinal + 1 < p.page_count) return 'series.resume'
  return allRead ? 'series.reread' : 'series.read'
}

/** Demande de téléchargement d'un tome, avec ce qu'il faut pour le retrouver hors ligne. */
function offlineRequest(series: SeriesDetail, volume: SeriesVolume, label: string) {
  const { kind, number, number_end, file_name } = volume
  return { volumeId: volume.volume_id, seriesId: series.id, series: series.name, label, volume: { kind, number, number_end, file_name } }
}

/** Tous les tomes lisibles de la série pas encore gardés, dans l'ordre de la série. */
function DownloadSeries({ series }: { series: SeriesDetail }) {
  const { t, i18n } = useTranslation()
  const { downloads, queue } = useOffline()
  const known = new Set([...downloads, ...queue].map((d) => d.volumeId))
  const missing = series.volumes.filter((v) => v.page_count > 0 && !known.has(v.volume_id))
  if (missing.length === 0) return null
  return (
    <Button
      size="lg"
      variant="secondary"
      onClick={() => enqueue(missing.map((v) => offlineRequest(series, v, volumeLabel(v, t, i18n.language))))}
    >
      <Download aria-hidden />
      {t('offline.downloadSeries')}
    </Button>
  )
}

function VolumeCard({ volume, series, eager }: { volume: SeriesVolume; series: SeriesDetail; eager: boolean }) {
  const { t, i18n } = useTranslation()
  const label = volumeLabel(volume, t, i18n.language)
  const p = volume.progress
  const reading = p !== undefined && !p.finished
  const title = volumeTitle(volume.title, series.name)
  const { downloads, queue } = useOffline()
  const job = queue.findIndex((j) => j.volumeId === volume.volume_id)
  const offline =
    job === 0
      ? { text: t('offline.percent', { percent: queue[0].total ? queue[0].done / queue[0].total : 0 }) }
      : job > 0
        ? { text: t('offline.waiting') }
        : downloads.some((d) => d.volumeId === volume.volume_id)
          ? { text: t('offline.downloaded') }
          : null
  // Problème du scan et « Lu » ensemble : l'un n'efface pas l'autre.
  const badges = [
    ...(volume.status === 'error' ? [{ text: t('volume.statusError'), tone: 'error' as const }] : []),
    ...(volume.status === 'warning' ? [{ text: t('volume.statusWarning') }] : []),
    ...(p?.finished ? [{ text: t('volume.read') }] : []),
    ...(offline ? [offline] : []),
  ]
  return (
    <CoverCard
      to={`/read/${volume.volume_id}`}
      title={title ? `${label} · ${title}` : label}
      subtitle={
        reading ? t('home.pageOf', { current: p.ordinal + 1, total: p.page_count }) : t('counts.pages', { count: volume.page_count })
      }
      coverPageId={volume.cover_page_id}
      libraryId={series.library_id}
      progress={reading ? (p.ordinal + 1) / p.page_count : null}
      progressLabel={t('volume.progress', { label })}
      badges={badges}
      actions={<VolumeMenu volume={volume} label={label} request={offlineRequest(series, volume, label)} state={job >= 0 ? 'queued' : offline ? 'downloaded' : 'none'} />}
      eager={eager}
    />
  )
}

/** Actions d'un tome : marquer lu ou non lu, le garder pour lire hors ligne, voir les problèmes du
 * dernier scan. */
function VolumeMenu({
  volume,
  label,
  request,
  state,
}: {
  volume: SeriesVolume
  label: string
  request: ReturnType<typeof offlineRequest>
  state: 'none' | 'queued' | 'downloaded'
}) {
  const { t } = useTranslation()
  const queryClient = useQueryClient()
  const [issuesOpen, setIssuesOpen] = useState(false)
  const [editing, setEditing] = useState(false)
  const admin = useIsAdmin()
  const id = volume.volume_id
  const mark = useMutation({
    // « Lu » = la dernière page atteinte, comme dans le lecteur ; « non lu » efface la progression.
    mutationFn: async (read: boolean) => {
      if (!read) return void (await api.clearProgress(id))
      const pages = await api.pages(id)
      await api.markVolumeRead(id, pages[pages.length - 1].id)
    },
    onSuccess: () => {
      for (const queryKey of [...LISTS, ['volumes', id]]) void queryClient.invalidateQueries({ queryKey })
    },
    onError: toastFailure(t('series.markFailed'), t),
  })
  return (
    <>
      <DropdownMenu>
        <DropdownMenuTrigger
          aria-label={t('series.actions', { label })}
          // Pastille de 36 px, zone de toucher de 44 px.
          className="relative flex size-9 items-center justify-center rounded-full bg-black/70 text-white transition-colors after:absolute after:-inset-1 hover:bg-black/90"
        >
          <EllipsisVertical aria-hidden className="size-5" />
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end">
          {!volume.progress?.finished && volume.page_count > 0 && (
            <DropdownMenuItem onSelect={() => mark.mutate(true)}>{t('series.markRead')}</DropdownMenuItem>
          )}
          {volume.progress && <DropdownMenuItem onSelect={() => mark.mutate(false)}>{t('series.markUnread')}</DropdownMenuItem>}
          {state === 'none' && volume.page_count > 0 && (
            <DropdownMenuItem onSelect={() => enqueue([request])}>{t('offline.download')}</DropdownMenuItem>
          )}
          {state === 'queued' && <DropdownMenuItem onSelect={() => cancel(id)}>{t('offline.cancel')}</DropdownMenuItem>}
          {state === 'downloaded' && <DropdownMenuItem onSelect={() => void remove(id)}>{t('offline.remove')}</DropdownMenuItem>}
          <DropdownMenuItem onSelect={() => setIssuesOpen(true)}>{t('series.issues')}</DropdownMenuItem>
          {admin && <DropdownMenuItem onSelect={() => setEditing(true)}>{t('series.edit')}</DropdownMenuItem>}
        </DropdownMenuContent>
      </DropdownMenu>
      <Dialog open={issuesOpen} onOpenChange={setIssuesOpen}>
        {issuesOpen && <IssuesDialog volumeId={id} label={label} file={volume.file_name} />}
      </Dialog>
      <Dialog open={editing} onOpenChange={setEditing}>
        {editing && <EditVolumeDialog volumeId={id} label={label} onDone={() => setEditing(false)} />}
      </Dialog>
    </>
  )
}

/** Problèmes du dernier scan d'un tome, traduits d'après leur code stable. */
function IssuesDialog({ volumeId, label, file }: { volumeId: string; label: string; file: string }) {
  const { t } = useTranslation()
  const volume = useVolume(volumeId)
  return (
    <DialogContent closeLabel={t('common.close')}>
      <DialogHeader>
        <DialogTitle>{t('series.issuesTitle', { label })}</DialogTitle>
        <DialogDescription className="[overflow-wrap:anywhere]">{t('series.issuesDescription', { file })}</DialogDescription>
      </DialogHeader>
      <QueryState query={volume} isEmpty={(v) => v.issues.length === 0} empty={<p>{t('series.noIssues')}</p>}>
        {(v) => (
          <ul className="space-y-3">
            {v.issues.map((issue, i) => (
              <li key={i} className="rounded-md bg-background p-3">
                <p className={issue.severity === 'error' ? 'font-medium text-destructive' : 'font-medium'}>
                  {t(`severity.${issue.severity}`)} · {issueText(issue, t)}
                </p>
                {issue.entry && <p className="mt-1 font-mono text-xs [overflow-wrap:anywhere] text-muted-foreground">{issue.entry}</p>}
              </li>
            ))}
          </ul>
        )}
      </QueryState>
    </DialogContent>
  )
}
