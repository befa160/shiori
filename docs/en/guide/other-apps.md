# Reading in another app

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

## Limits

- The page you reach in the other app **does not come back** to Shiori: OPDS has no provision for it.
- Volumes are downloaded whole; page-by-page reading (the PSE extension) is not offered.
- Deleting the token cuts off the app; volumes already downloaded stay on it.
