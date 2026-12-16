//! Position de lecture échangée avec KOReader (1.6b) : il désigne le tome par une empreinte et
//! la page par son numéro à lui ([`shiori_core::koreader`]), traduits ici en identités stables.

use shiori_core::{PageId, VolumeId, koreader};
use sqlx::Row;

use crate::{Db, Error, SaveProgress, Viewer};

/// Position rendue à KOReader.
#[derive(Debug, Clone, PartialEq)]
pub struct KoreaderPosition {
    /// Numéro de la page dans KOReader, à partir de 1.
    pub page: usize,
    pub pages: usize,
    /// Secondes depuis 1970.
    pub timestamp: i64,
    /// Nom et identifiant de l'appareil KOReader, si c'est lui qui a envoyé cette position.
    pub device: Option<(String, String)>,
}

impl Db {
    /// Retient l'empreinte d'un tome téléchargé. Deux fichiers peuvent avoir la même (elle ne lit
    /// que des extraits) : le dernier téléchargé l'emporte.
    pub async fn remember_koreader(
        &self,
        fingerprint: &str,
        volume: &VolumeId,
    ) -> Result<(), Error> {
        sqlx::query(
            "INSERT INTO koreader_documents (fingerprint, volume_id) VALUES (?, ?)
             ON CONFLICT (fingerprint) DO UPDATE SET volume_id = excluded.volume_id
             WHERE volume_id <> excluded.volume_id",
        )
        .bind(fingerprint)
        .bind(volume.to_string())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Tome d'une empreinte et ses pages dans l'ordre de KOReader ; `None` si l'empreinte est
    /// inconnue ou si le compte ne voit pas ce tome.
    async fn koreader_pages(
        &self,
        viewer: &Viewer,
        fingerprint: &str,
    ) -> Result<Option<(VolumeId, Vec<String>)>, Error> {
        let Some(row) = sqlx::query(
            "SELECT v.id, v.format FROM koreader_documents k JOIN volumes v ON v.id = k.volume_id
             WHERE k.fingerprint = ?",
        )
        .bind(fingerprint)
        .fetch_optional(&self.pool)
        .await?
        else {
            return Ok(None);
        };
        let id: &str = row.get("id");
        if !self.volume_visible_str(viewer, id).await? {
            return Ok(None);
        }
        let (ids, names): (Vec<String>, Vec<String>) =
            sqlx::query_as("SELECT id, entry_name FROM pages WHERE volume_id = ? ORDER BY ordinal")
                .bind(id)
                .fetch_all(&self.pool)
                .await?
                .into_iter()
                .unzip();
        let pages = koreader::page_order(row.get("format"), &names)
            .into_iter()
            .map(|i| ids[i].clone())
            .collect();
        let id = id.parse().map_err(|e| Error::Decode(Box::new(e)))?;
        Ok(Some((id, pages)))
    }

    /// Enregistre la page `number` (à partir de 1) lue dans KOReader ; `false` si le document
    /// n'est pas un tome connu. Au-delà de la dernière page : la dernière.
    pub async fn save_koreader_position(
        &self,
        viewer: &Viewer,
        fingerprint: &str,
        number: usize,
        (device, device_id): (&str, &str),
    ) -> Result<bool, Error> {
        let Some((volume, pages)) = self.koreader_pages(viewer, fingerprint).await? else {
            return Ok(false);
        };
        let Some(page) = pages.get(number.saturating_sub(1)).or(pages.last()) else {
            return Ok(false);
        };
        let page: PageId = page.parse().map_err(|e| Error::Decode(Box::new(e)))?;
        let SaveProgress::Saved(progress) = self.save_progress(viewer, &volume, &page).await?
        else {
            return Ok(false);
        };
        sqlx::query(
            "INSERT INTO koreader_devices (user_id, volume_id, device, device_id, saved_at)
             VALUES (?, ?, ?, ?, ?)
             ON CONFLICT (user_id, volume_id) DO UPDATE SET device = excluded.device,
               device_id = excluded.device_id, saved_at = excluded.saved_at",
        )
        .bind(viewer.user)
        .bind(volume.to_string())
        .bind(device)
        .bind(device_id)
        .bind(progress.updated_at)
        .execute(&self.pool)
        .await?;
        Ok(true)
    }

    /// Position du compte dans ce document ; `None` s'il est inconnu, jamais ouvert, ou si la
    /// page n'existe pas dans KOReader (AVIF).
    pub async fn koreader_position(
        &self,
        viewer: &Viewer,
        fingerprint: &str,
    ) -> Result<Option<KoreaderPosition>, Error> {
        let Some((volume, pages)) = self.koreader_pages(viewer, fingerprint).await? else {
            return Ok(None);
        };
        let Some(row) = sqlx::query(
            "SELECT r.page_id, CAST(strftime('%s', r.updated_at) AS INTEGER) AS at,
                    d.device, d.device_id
             FROM reading_progress r
             LEFT JOIN koreader_devices d ON d.user_id = r.user_id AND d.volume_id = r.volume_id
                                         AND d.saved_at = r.updated_at
             WHERE r.user_id = ? AND r.volume_id = ?",
        )
        .bind(viewer.user)
        .bind(volume.to_string())
        .fetch_optional(&self.pool)
        .await?
        else {
            return Ok(None);
        };
        let page: &str = row.get("page_id");
        Ok(pages
            .iter()
            .position(|p| p == page)
            .map(|i| KoreaderPosition {
                page: i + 1,
                pages: pages.len(),
                timestamp: row.get("at"),
                device: row
                    .get::<Option<String>, _>("device")
                    .zip(row.get("device_id")),
            }))
    }
}
