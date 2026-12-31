import { Play } from 'lucide-react'
import { type ReactNode, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { Link } from 'react-router'
import { type Width, coverImageUrl, pageImageUrl } from '@/api/client'
import { useLibraries } from '@/api/queries'
import type { ContinueItem, NewVolume, SeriesSummary } from '@/api/types'
import { volumeLabel } from '@/browse/labels'
import { CardMenuTrigger } from '@/browse/Parts'
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem } from '@/components/ui/dropdown-menu'
import { cn } from '@/lib/utils'
import { titleHue } from './titleHue'
import { Skeleton } from '@/components/ui/skeleton'
import { SeriesReadMenu } from '@/browse/SeriesReadMenu'

// Cartes de couverture (DESIGN_SYSTEM.md, « Carte de couverture », « Couverture de repli »).

const THUMBS = [160, 320, 480] as const
// Largeur affichée : la moitié de l'écran sur mobile (deux colonnes), 12 rem au plus ailleurs.
const SIZES = '(min-width: 640px) 12rem, 45vw'
// Double couverture : seule une moitié se voit, il faut deux fois plus de pixels.
const WIDE_THUMBS = [320, 640, 1080] as const
const WIDE_SIZES = '(min-width: 640px) 24rem, 90vw'

/** Couverture générée : dégradé sombre (16 % de luminosité au plus, contraste vérifié), titre
 * et auteur dessous. Comme une vraie couverture, elle reste sombre dans tous les thèmes. */
export function FallbackCover({ title, author }: { title: string; author?: string }) {
  return (
    <div
      aria-hidden
      data-testid="fallback-cover"
      className="flex size-full flex-col items-center justify-center gap-1 p-3 text-center break-words"
      style={{ background: `linear-gradient(to bottom, hsl(${titleHue(title)} 35% 16%), #121212)` }}
    >
      <span className="line-clamp-4 font-semibold text-zinc-100">{title}</span>
      {author && <span className="line-clamp-2 text-sm text-zinc-400">{author}</span>}
    </div>
  )
}

/** Miniature JPEG du serveur : couverture d'une source (`imageId`) si elle a été choisie, sinon
 * la page ; couverture de repli si rien n'existe ou ne se charge. Une page plus large que haute
 * (jaquette dépliée : dos, tranche, face avant) ne montre que sa face avant, à gauche en manga
 * (reliure à droite), à droite en BD ; un webtoon reste centré. */
export function Cover({
  pageId,
  imageId = null,
  libraryId,
  title,
  author,
  eager,
}: {
  pageId: string | null
  imageId?: string | null
  /** Bibliothèque de la série : son type dit de quel côté est la face avant. */
  libraryId?: number
  title: string
  author?: string
  eager: boolean
}) {
  const [failed, setFailed] = useState(false)
  const [wide, setWide] = useState(false)
  const kind = useLibraries().data?.find((l) => l.id === libraryId)?.kind
  // shortcut: côté d'après le type de la bibliothèque, pas le sens de lecture imposé par une série ; l'exposer dans les listes si une série le contredit.
  const side = imageId === null && wide ? (kind === 'manga' ? 'object-left' : kind === 'comics' ? 'object-right' : null) : null
  if ((pageId === null && imageId === null) || failed) return <FallbackCover title={title} author={author} />
  const url = (width: Width) =>
    imageId !== null ? coverImageUrl(imageId, { width, format: 'jpeg' }) : pageImageUrl(pageId as string, { width, format: 'jpeg' })
  return (
    <img
      src={url(320)}
      srcSet={(side ? WIDE_THUMBS : THUMBS).map((width) => `${url(width)} ${width}w`).join(', ')}
      sizes={side ? WIDE_SIZES : SIZES}
      alt=""
      loading={eager ? 'eager' : 'lazy'}
      decoding="async"
      onLoad={(e) => setWide(e.currentTarget.naturalWidth > e.currentTarget.naturalHeight)}
      onError={() => setFailed(true)}
      data-side={side ?? undefined}
      className={cn('size-full object-cover transition-transform duration-200 ease-out group-hover:scale-[1.03]', side)}
    />
  )
}

export interface CoverCardProps {
  to: string
  title: string
  subtitle: string
  /** Sous le titre de la couverture de repli. */
  author?: string
  coverPageId: string | null
  /** Bibliothèque de la série, pour cadrer une double couverture sur sa face avant. */
  libraryId?: number
  /** Couverture d'une source choisie : l'emporte sur la page. */
  coverImageId?: string | null
  /** Barre ambre en bas de la couverture, de 0 à 1 ; absente si `null`. */
  progress: number | null
  progressLabel?: string
  /** Pastilles en haut à gauche, les unes sous les autres (« Avertissement » et « Lu » ensemble) ;
   * `error` sur fond rouge foncé (le mot porte le sens). */
  badges?: { text: string; tone?: 'error' }[]
  /** Menu d'actions en haut à droite de la couverture, toujours visible (toucher). */
  actions?: ReactNode
  /** Bouton « Lire » au survol (bureau) et au clavier. */
  quickRead?: { to: string; label: string }
  /** Couvertures du premier écran : chargées tout de suite. */
  eager?: boolean
}

export function CoverCard({ to, title, subtitle, author, coverPageId, libraryId, coverImageId, progress, progressLabel, badges = [], actions, quickRead, eager = false }: CoverCardProps) {
  return (
    <div className="group relative">
      {/* Texte d'abord dans le DOM (le lecteur d'écran annonce le titre en premier), couverture
          au-dessus à l'écran. */}
      <Link to={to} className="flex flex-col-reverse rounded-md active:brightness-90">
        <div className="mt-2">
          <p title={title} className="line-clamp-2 text-sm font-medium break-words">
            {title}
          </p>
          <p className="line-clamp-1 text-sm text-muted-foreground">{subtitle}</p>
        </div>
        <div className="relative aspect-[2/3] overflow-hidden rounded-md bg-card ring-1 ring-transparent transition-shadow group-hover:ring-foreground/15">
          {/* `key` : une autre couverture repart sans l'échec de la précédente. */}
          <Cover key={coverImageId ?? coverPageId} pageId={coverPageId} imageId={coverImageId} libraryId={libraryId} title={title} author={author} eager={eager} />
          {badges.length > 0 && (
            // Tronquées avant le menu d'actions (en haut à droite) sur une carte étroite.
            <div className="absolute top-2 left-2 flex max-w-[calc(100%-3.5rem)] flex-col items-start gap-1">
              {badges.map((badge) => (
                <span
                  key={badge.text}
                  className={cn(
                    'max-w-full truncate rounded-full px-2 py-0.5 text-xs font-medium',
                    badge.tone === 'error' ? 'bg-destructive-fill text-white' : 'bg-black/80 text-white',
                  )}
                >
                  {badge.text}
                </span>
              ))}
            </div>
          )}
          {progress !== null && (
            <div
              role="progressbar"
              aria-label={progressLabel}
              aria-valuemin={0}
              aria-valuemax={100}
              aria-valuenow={Math.round(progress * 100)}
              className="absolute inset-x-0 bottom-0 h-1 bg-black/80"
            >
              <div className="h-full bg-primary" style={{ width: `${progress * 100}%` }} />
            </div>
          )}
        </div>
      </Link>
      {actions && <div className="absolute top-1 right-1">{actions}</div>}
      {quickRead && (
        // Calque de la taille de la couverture, pour poser le bouton en bas à droite de l'image.
        <div className="pointer-events-none absolute inset-x-0 top-0 aspect-[2/3]">
          <Link
            to={quickRead.to}
            aria-label={quickRead.label}
            title={quickRead.label}
            className="pointer-events-auto absolute right-2 bottom-3 hidden size-11 items-center justify-center rounded-full bg-primary text-primary-foreground opacity-0 shadow-md transition-opacity duration-150 group-hover:opacity-100 focus-visible:opacity-100 [@media(hover:hover)]:flex"
          >
            <Play aria-hidden className="size-5 fill-current" />
          </Link>
        </div>
      )}
    </div>
  )
}

/** Grille de couvertures, sans breakpoint (DESIGN_SYSTEM.md, « Grille de couvertures »). */
export const COVER_GRID = 'grid grid-cols-[repeat(auto-fill,minmax(9rem,1fr))] gap-3 lg:gap-4'

export function CoverGrid({ children }: { children: ReactNode }) {
  return <ul className={COVER_GRID}>{children}</ul>
}

/** Étagère défilante : défilement natif accroché aux cartes, sans barre visible, jusqu'aux bords. */
export function Shelf({ children }: { children: ReactNode }) {
  return (
    <ul className="scrollbar-none -mx-4 flex snap-x snap-mandatory scroll-px-4 gap-3 overflow-x-auto px-4 pb-1 lg:-mx-8 lg:scroll-px-8 lg:gap-4 lg:px-8 [&>li]:w-36 [&>li]:shrink-0 [&>li]:snap-start lg:[&>li]:w-40">
      {children}
    </ul>
  )
}

/** Chargement : des couvertures vides à la forme des vraies. */
export function CoverSkeletons({ grid = false }: { grid?: boolean }) {
  const { t } = useTranslation()
  const List = grid ? CoverGrid : Shelf
  return (
    <div aria-busy="true">
      <span className="sr-only">{t('common.loading')}</span>
      <List>
        {Array.from({ length: grid ? 12 : 6 }, (_, i) => (
          <li key={i}>
            <Skeleton className="aspect-[2/3] rounded-md bg-card" />
            <Skeleton className="mt-2 h-4 w-3/4 bg-card" />
          </li>
        ))}
      </List>
    </div>
  )
}

/** Une série : progression en tomes lus, « Lire » ouvre le tome à reprendre. */
export function SeriesCard({ series, eager }: { series: SeriesSummary; eager?: boolean }) {
  const { t } = useTranslation()
  const resume = series.resume_volume_id
  const authors = series.authors.join(', ')
  return (
    <CoverCard
      to={`/series/${series.id}`}
      title={series.name}
      // Auteur ou, à défaut, nombre de tomes (DESIGN_SYSTEM.md, « Carte de couverture »).
      subtitle={authors || t('counts.volumes', { count: series.volume_count })}
      author={authors}
      coverPageId={series.cover_page_id}
      libraryId={series.library_id}
      coverImageId={series.cover_image_id}
      // Avancement en pages : un webtoon d'un seul tome, commencé, a aussi sa barre.
      progress={series.reading_status === 'in_progress' ? series.pages_read / Math.max(series.page_count, 1) : null}
      progressLabel={t('library.percentRead', { percent: series.pages_read / Math.max(series.page_count, 1) })}
      badges={series.reading_status === 'read' ? [{ text: t('volume.read') }] : undefined}
      quickRead={resume ? { to: `/read/${resume}`, label: t('library.readNamed', { name: series.name }) } : undefined}
      actions={
        series.volume_count > 0 && (
          <SeriesReadMenu id={series.id} name={series.name} status={series.reading_status} volumes={series.volume_count} card />
        )
      }
      eager={eager}
    />
  )
}

/** Menu d'une vignette de l'accueil qui ouvre un tome : il mène à la page de la série. */
function OpenSeriesMenu({ item }: { item: ContinueItem | NewVolume }) {
  const { t, i18n } = useTranslation()
  const label = `${item.series_name} · ${volumeLabel(item.volume, t, i18n.language)}`
  return (
    <DropdownMenu>
      <CardMenuTrigger label={t('series.actions', { label })} />
      <DropdownMenuContent align="end">
        <DropdownMenuItem asChild>
          <Link to={`/series/${item.series_id}`}>{t('home.openSeries')}</Link>
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

/** Tome nouveau d'une série suivie : il ouvre le tome. */
export function NewCard({ item, eager }: { item: NewVolume; eager?: boolean }) {
  const { t, i18n } = useTranslation()
  const { volume } = item
  return (
    <CoverCard
      to={`/read/${volume.volume_id}`}
      title={item.series_name}
      subtitle={volumeLabel(volume, t, i18n.language)}
      coverPageId={volume.cover_page_id}
      libraryId={item.library_id}
      progress={null}
      badges={[{ text: t('home.newBadge') }]}
      actions={<OpenSeriesMenu item={item} />}
      eager={eager}
    />
  )
}

/** Une entrée de « Continuer la lecture » : le tome en cours (avec sa page) ou le suivant. */
export function ContinueCard({ item, eager }: { item: ContinueItem; eager?: boolean }) {
  const { t, i18n } = useTranslation()
  const { volume } = item
  const label = volumeLabel(volume, t, i18n.language)
  const progress = volume.progress
  return (
    <CoverCard
      to={`/read/${volume.volume_id}`}
      title={item.series_name}
      subtitle={progress ? `${label} · ${t('home.pageOf', { current: progress.ordinal + 1, total: progress.page_count })}` : label}
      coverPageId={volume.cover_page_id}
      libraryId={item.library_id}
      progress={progress ? (progress.ordinal + 1) / progress.page_count : null}
      progressLabel={t('volume.progress', { label })}
      badges={progress ? undefined : [{ text: t('home.next') }]}
      actions={<OpenSeriesMenu item={item} />}
      eager={eager}
    />
  )
}
