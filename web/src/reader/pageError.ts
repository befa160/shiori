import { pageImageUrl, responseError } from '@/api/client'
import i18n from '@/i18n'
import { errorText } from '@/i18n/errors'

/** La cause d'un échec d'affichage, demandée au serveur (une balise <img> ne la donne pas) ;
 * `null` si la page répond bien maintenant (coupure passagère) : la requête est alors coupée dès
 * les en-têtes, sans télécharger l'image (`no-store` : le service worker ne la lit pas pour son
 * cache). */
export async function pageError(pageId: string): Promise<string | null> {
  const controller = new AbortController()
  try {
    const response = await fetch(pageImageUrl(pageId), { headers: { accept: 'application/json' }, cache: 'no-store', signal: controller.signal })
    if (response.ok) {
      controller.abort()
      return null
    }
    return errorText(await responseError(response), i18n.t)
  } catch {
    return i18n.t('reader.pageFailed')
  }
}
