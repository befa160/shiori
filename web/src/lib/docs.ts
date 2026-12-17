/** Adresse de la documentation publiée, dans la langue de l'interface (anglais à la racine,
 * français sous `fr/`). */
const DOCS = 'https://befa160.github.io/shiori/'

export function docsUrl(language: string, page = ''): string {
  return `${DOCS}${language.startsWith('fr') ? 'fr/' : ''}${page}`
}
