import { useTranslation } from 'react-i18next'
import { useLibraries, useLibrarySeries } from '@/api/queries'
import { INDEX_MIN } from '@/library/AlphabetIndex'
import { CoverSkeletons } from '@/library/Covers'
import { byName, letterAnchors } from '@/library/filters'
import { SeriesGrid } from '@/library/SeriesGrid'
import { BackLink, QueryState } from './Parts'

export function LibraryPage({ id }: { id: number }) {
  const { t } = useTranslation()
  const series = useLibrarySeries(id)
  // Le nom vient de la liste des bibliothèques, souvent déjà en cache.
  const name = useLibraries().data?.find((l) => l.id === id)?.name ?? t('library.fallbackName')
  return (
    <section className="space-y-4">
      <title>{`${name} · Shiori`}</title>
      <BackLink to="/" label={t('home.title')} />
      <h1 title={name} className="line-clamp-2 text-2xl font-semibold break-words">
        {name}
      </h1>
      <QueryState
        query={series}
        isEmpty={(list) => list.length === 0}
        empty={<p>{t('library.empty')}</p>}
        notFound={t('library.notFound')}
        loading={<CoverSkeletons grid />}
      >
        {(unsorted) => {
          const list = unsorted.toSorted(byName)
          const anchors = list.length >= INDEX_MIN ? letterAnchors(list) : null
          return <SeriesGrid list={list} anchors={anchors} />
        }}
      </QueryState>
    </section>
  )
}
