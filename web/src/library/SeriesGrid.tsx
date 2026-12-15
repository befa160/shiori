import { memo, useEffect, useLayoutEffect, useRef, useState } from 'react'
import { flushSync } from 'react-dom'
import type { SeriesSummary } from '@/api/types'
import { cn } from '@/lib/utils'
import { AlphabetIndex } from './AlphabetIndex'
import { COVER_GRID, SeriesCard } from './Covers'

/** Premier écran : cartes créées et couvertures chargées tout de suite. */
const FIRST = 12

/** Temps de création de cartes par image affichée : le reste attend l'image suivante, le
 * défilement reste fluide sur une tablette et les titres patientent. */
const BUDGET_MS = 24

interface Place {
  near: boolean
  /** Crée ou retire la carte ; rend ce qui est vraiment affiché. */
  setNear: (near: boolean) => boolean
}

const places = new Map<Element, Place>()
/** Places à remplir ou à vider. */
const waiting = new Set<Element>()
let observer: IntersectionObserver | undefined
let frame = 0

function work() {
  const start = performance.now()
  // Au plus près du centre de l'écran d'abord ; ce qui s'éloigne se vide en dernier.
  const middle = innerHeight / 2
  const order = [...waiting]
    .map((element) => {
      const { top, bottom } = element.getBoundingClientRect()
      return { element, distance: Math.abs((top + bottom) / 2 - middle) }
    })
    .sort((a, b) => a.distance - b.distance)
  for (const { element } of order) {
    waiting.delete(element)
    const place = places.get(element)
    if (!place) continue
    place.near = flushSync(() => place.setNear(!place.near))
    if (performance.now() - start > BUDGET_MS) break
  }
  frame = waiting.size > 0 ? requestAnimationFrame(work) : 0
}

/** Suit `element`, qui se remplit à moins d'un écran de ce qui est affiché et se vide au-delà. Un
 * seul observateur pour toute la grille. */
function watch(element: Element, place: Place) {
  observer ??= new IntersectionObserver(
    (entries) => {
      for (const { target, isIntersecting } of entries) {
        if (places.get(target)?.near === isIntersecting) waiting.delete(target)
        else waiting.add(target)
      }
      if (waiting.size > 0 && !frame) frame = requestAnimationFrame(work)
    },
    { rootMargin: '100% 0px' },
  )
  const current = observer
  places.set(element, place)
  current.observe(element)
  return () => {
    current.unobserve(element)
    places.delete(element)
    waiting.delete(element)
  }
}

/** Rangées par bloc. */
const ROWS = 10

/** Grille de séries, avec l'index alphabétique si `anchors` est donné. Des milliers de cartes
 * bloqueraient une tablette plus d'une minute : seules celles proches de l'écran sont créées. Les
 * rangées vont par blocs que le navigateur ignore hors de l'écran (`content-visibility`) : dans une
 * seule grille, chaque carte créée referait la mise en page de toutes les autres. */
export function SeriesGrid({ list, anchors }: { list: SeriesSummary[]; anchors: Map<number, string> | null }) {
  const root = useRef<HTMLDivElement>(null)
  // Mesurées sur le premier bloc, avant l'affichage : la grille CSS décide seule des colonnes.
  const [grid, setGrid] = useState({ columns: 0, height: 0 })
  useLayoutEffect(() => {
    const measure = () => {
      const block = root.current!.firstElementChild!
      const style = getComputedStyle(block)
      const columns = style.gridTemplateColumns.split(' ').length
      const gap = parseFloat(style.rowGap) || 0
      const height = ROWS * (block.firstElementChild!.getBoundingClientRect().height + gap) - gap
      setGrid((old) => (old.columns === columns && old.height === height ? old : { columns, height }))
    }
    measure()
    const resize = new ResizeObserver(measure)
    resize.observe(root.current!)
    return () => resize.disconnect()
  }, [])
  const size = grid.columns * ROWS || FIRST
  const blocks = grid.columns ? Math.ceil(list.length / size) : 1
  return (
    <>
      <div ref={root} role="list" className="flex flex-col gap-3 lg:gap-4">
        {Array.from({ length: blocks }, (_, b) => (
          <div
            key={b}
            role="presentation"
            // Marge intérieure : le contour d'une carte au bord du bloc n'est pas coupé.
            className={cn(COVER_GRID, '-m-1 p-1 [content-visibility:auto]')}
            // Le dernier bloc, souvent incomplet, prend sa vraie hauteur.
            style={b < blocks - 1 ? { containIntrinsicHeight: `${grid.height}px` } : { contentVisibility: 'visible' }}
          >
            {list.slice(b * size, (b + 1) * size).map((s, i) => (
              <Item key={s.id} series={s} letter={anchors?.get(s.id)} first={b * size + i < FIRST} />
            ))}
          </div>
        ))}
      </div>
      {anchors && <AlphabetIndex letters={new Set(anchors.values())} />}
    </>
  )
}

/** Place d'une série : toujours dans la page, à la hauteur d'une carte au titre sur deux lignes
 * (`before`), pour que la page ne bouge jamais. Loin de l'écran il ne reste que le titre, lisible
 * en défilant vite et trouvé par la recherche du navigateur. */
const Item = memo(function Item({ series, letter, first }: { series: SeriesSummary; letter?: string; first: boolean }) {
  const ref = useRef<HTMLDivElement>(null)
  const [near, setNear] = useState(first)
  const atMount = useRef(first)
  useEffect(() => {
    const item = ref.current!
    // La carte qui a le focus reste : le clavier repartirait sinon du haut de la page.
    const show = (now: boolean) => {
      const kept = now || item.contains(document.activeElement)
      setNear(kept)
      return kept
    }
    return watch(item, { near: atMount.current, setNear: show })
  }, [])
  return (
    <div
      ref={ref}
      role="listitem"
      data-letter={letter}
      className="grid scroll-mt-6 grid-cols-1 *:col-start-1 *:row-start-1 before:col-start-1 before:row-start-1 before:mb-17 before:aspect-[2/3] before:rounded-md before:bg-card"
    >
      {near ? (
        <SeriesCard series={series} eager={first} />
      ) : (
        <p className="mb-5 line-clamp-2 min-h-10 self-end text-sm font-medium break-words">{series.name}</p>
      )}
    </div>
  )
})
