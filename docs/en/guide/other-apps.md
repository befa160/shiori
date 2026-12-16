# Reading in another app

Two ways, depending on the app:

- **KOReader** (Android, e-readers): [download volumes](#connecting-the-app), then read them even without a network, [resuming at the same page](#resuming-at-the-same-page-with-koreader);
- **Mihon** (Android): [read straight from the server](#reading-in-mihon).

Shiori offers an **OPDS 1.2** catalog: a compatible app browses your libraries, searches for a series and downloads volumes. The catalog is designed for [KOReader](https://koreader.rocks/) (Android, e-readers); another OPDS 1.x app should work.

## Connecting the app

1. In Shiori, **Account → API tokens**, create a token named after the app and copy it: it is shown only once.
2. In the same place, copy the **OPDS catalog** address, for example `https://shiori.example/api/opds`.
3. In the app, add a catalog with this address. **User name**: anything you like. **Password**: the token, not your account's password.

In KOReader: search menu → **OPDS catalog**, then the add button.

::: warning Away from home, HTTPS only
The app sends the token with every request. Over the Internet, the address must start with `https://` ([network and HTTPS](/en/installation/network)).
:::

## What the catalog shows

- **Continue reading**, **New volumes** of the series you follow, and **To read**;
- **All series**, then each library and each collection your account can see;
- **search**, in titles, alternative titles and authors, ignoring accents and case.

A volume is downloaded exactly as it is on the server (CBZ, CBR or PDF), without conversion.

## Resuming at the same page with KOReader

KOReader can exchange the page you are on with Shiori, both ways.

1. **Download the volume from the OPDS catalog**: that is how Shiori recognizes it later. A volume copied some other way, or downloaded before version 1.5.2, must be downloaded once more.
2. In Shiori, **Account → API tokens**, copy the **sync** address, for example `https://shiori.example/api/koreader`.
3. In KOReader, open a book, then the **Progress sync** menu: give this address to **Custom sync server**.
4. In the same place, **Register / Login**. **User name**: the token. **Password**: anything you like, but not empty. Choose **Login**, not Register.
5. Turn on **Automatically keep documents in sync**; otherwise you exchange positions by hand from this menu.

The last page sent wins. If you read a volume in KOReader without a network and then continue it in Shiori, KOReader's page arrives later and replaces the other one: KOReader does not send the time of reading.

On opening, KOReader offers to move forward to Shiori's page. To go **back**, its default setting is to do nothing (**Sync behavior** in the same menu).

## Reading in Mihon

[Mihon](https://mihon.app/) reads your series page by page, without downloading them first. Shiori presents itself as a Komga server: the extension to install is **Komga**.

1. In Shiori, **Account → API tokens**, create a token for Mihon and copy it, then copy the **Read in Mihon** address, for example `https://shiori.example/api/komga`.
2. In Mihon, install the **Komga** extension. It comes from a third-party repository (Keiyoushi), which you add yourself in Mihon's settings.
3. In the extension's settings, give the address to **Address** and the token to **API key**. Leave **Username** and **Password** empty.
4. To bring the volumes you read back to Shiori: in Mihon's settings, under **Tracking**, turn on **Komga**.

What goes between the two:

- a volume **finished** in Mihon is marked as read in Shiori, **and so are all the ones before it**: Mihon only sends the highest number read. A volume read in Shiori is also read in Mihon once it refreshes its tracking;
- the **current page** does not travel: Mihon does not send it;
- neither does "mark as unread", and volumes read in Mihon do not count in your statistics.

When numbers repeat (volumes and chapters mixed) or start at 0, Mihon follows the position of the volume in the series; its name keeps the real number.

The Komga extension is written by others: one of its updates may require a fix in Shiori.

## Limits

- Outside KOReader and Mihon, the page you reach in the other app **does not come back** to Shiori: OPDS has no provision for it.
- KOReader does not show the AVIF pages of an archive: Shiori sends it no position on those pages.
- In KOReader, keep recognizing documents by their content (**Binary**, the default), not by their name.
- Volumes are downloaded whole; page-by-page reading (the PSE extension) is not offered.
- In Mihon, the **Books** search and opening a series in the built-in browser do not work; **Read lists** stays empty, as Shiori has none.
- Deleting the token cuts off the app; volumes already downloaded stay on it.
