# Metadata

A series' information (title, alternative titles, summary, authors, genres, tags, year, publisher, publication status, cover, links) comes from three sources. The first one that answers wins, **field by field**:

1. **your edits** (the **Edit** button on the series page): an edited field is locked, and neither a rescan nor a web source replaces it; "Restore" hands it back to the sources;
2. **your files**: `ComicInfo.xml` and `index.json` in the archives, and for a PDF its properties (author, subject, keywords; its title and date are ignored, they are often those of the conversion tool), read when scanning; a January 1970 date is ignored too (a creation tool's blank date, badly converted);
3. **web sources**, if you allow them: AniList, MangaDex, Wikipedia, MangaUpdates and Comic Vine.

```mermaid
flowchart LR
  E["Your edits<br/>(locked)"] --> V{{"Field by field:<br/>the first source that answers"}}
  F["Files<br/>index.json, ComicInfo.xml, PDF"] --> V
  W["Web sources<br/>in the chosen order"] --> V
  V --> A["What is shown"]
```

The **displayed title** is the edited title, otherwise the files' one (`ComicInfo.xml`, `index.json`), otherwise the series name taken from your file and folder names. Web sources' titles are not used for it: a Japanese title in romaji or a word-for-word translation is not the title of your edition. They stay alternative titles, which search finds. One exception: an all-lowercase name (`one-piece`) takes the spelling of an entry with the same name ("One Piece").

A volume also has its own metadata (title, summary, date, authors), editable from its menu.

## Web sources

They are **off by default** (**Administration → Web metadata**). Only the series title is sent, with a generic client name; never a path, a file name or a user name. Once allowed:

- after each scan, a series is linked on its own if a single result has exactly its title; its names are tried in order (title from your files, folder name, then alternative titles), so an alternative title close to a sequel's title does not make the choice ambiguous; otherwise it is "to check";
- **Identify** (series page) shows each linked source first (refresh, use its cover, unlink), then searches a source and offers the results with their cover;
- an **unlinked** source stays unlinked: automatic identification no longer links it; to link it again, choose an entry in **Identify**;
- the order of the sources is set in the administration (by default, MangaDex first in French, AniList first in English, then Wikipedia, MangaUpdates and Comic Vine), and a series can impose its main source;
- **Wikipedia** is a fallback source: the article is searched on the Wikipedia of the interface language, and the linked entry keeps the summary in French and in English (the article's "Plot", "Synopsis", "Premise"… section, otherwise its introduction), with the link to each article; it only brings the summary and the link (no title, genres, tags or cover). Texts under the CC BY-SA license;
- **MangaUpdates** brings titles (including associated titles, useful for matching), an English summary, authors, genres, year, status, cover and link; it needs no key. A series already in the database is searched there at the next identification;
- **Comic Vine** (comics and graphic novels) brings titles and aliases, an English summary, year, cover and link. It needs a **free personal API key** (non-commercial use): create it on [comicvine.gamespot.com/api](https://comicvine.gamespot.com/api/), then paste it in **Administration → Web metadata**. The key stays on the server (it is in database backups) and is never shown again; "Clear key" removes it. Comic Vine limits each key to 200 requests per hour: it is used **only on request**, in the Identify window, never for automatic identification;
- **language comes before source**: the title and summary in the interface language are looked for in every linked source before English; for the same language, the main source, then the set order, decide;
- the genres of all linked sources add up, without duplicates ("Ecchi" comes from AniList, MangaDex does not have it), as do the first 5 tags of each source (AniList and MangaDex provide them, at most 10 per series); genres and tags from your files, if any, replace them;
- genres and tags from the sources (in English there) are shown translated into the interface language; search and the "Tags" filter find them in both languages;
- adult entries are excluded from searches, unless the administration allows them.

![Identify window: linked sources (AniList, Wikipedia) and possible entries from a MangaDex search](/screens/en/ecran_identifier.jpg)

## Periodic refresh

A linked entry is kept as it is and read again on request ("Refresh" in the Identify window). **Administration → Web metadata → Refresh linked entries** can also read it again on its own: **Never** (default), **Every week** or **Every month**. Every hour, Shiori reads again at most 100 entries older than that delay, oldest first, at each source's rate; if a source asks to wait or does not answer, it resumes the next hour. An entry that is not found keeps its data and shows the error. Nothing is sent while web metadata is disabled.

## Incomplete series

Shiori compares a series' **official number of volumes** with the volumes you have. That number comes, in the usual order, from your files (`<Count>` in a `ComicInfo.xml`, read when the volume is scanned), then from the web sources that give it (AniList, MangaDex, MangaUpdates; neither Wikipedia nor Comic Vine); it can be corrected in **Edit** ("Number of volumes").

- The series page shows the volumes present out of the total ("38 / 43 volumes") and the missing numbers, as ranges ("Missing volumes: 2, 6–8, 43"). A "T03-05" file counts as three volumes; a special (decimal number) or a chapter does not replace a volume.
- A series stored in chapters, or whose official count is unknown, is not compared.
- A **completed** series with missing volumes is **incomplete**: the "Incomplete (missing volumes)" filter of the series list shows them.
- An entry linked before 1.4 does not have the number of volumes yet: "Refresh" (Identify window) fetches it, or the periodic refresh below.

![An incomplete series: 5 volumes out of 9, missing volumes 3, 6–7 and 9](/screens/en/ecran_incomplete.jpg)

## Cover

A series' cover is the first page of its first volume, or the one you choose: any page, or a source's cover (kept by the server). Without a cover, Shiori draws one with the title and the author.

A page wider than it is tall (a scanned jacket laid flat: back, spine and front) only shows its **front**: on the left in a Manga library (bound on the right), on the right in a Comics library; a webtoon stays centered. The file is not changed, only the display is cropped.

A volume has its own cover too: its first page, or the one chosen in the reader (**Display** panel, "Use as volume cover"). A volume's menu (**⋮** on its cover, series page) offers **Edit** to the administrator: its title, and "Restore" to hand the title or the cover back to the files. The number comes from the file name: renaming the file changes it at the next scan.
