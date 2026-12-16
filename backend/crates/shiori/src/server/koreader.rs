//! Synchronisation de la position avec KOReader (1.6b) : le protocole de son greffon « Progress
//! sync », sous `/api/koreader`. Le jeton d'API est le nom d'utilisateur (`x-auth-user`) ; le mot
//! de passe, que KOReader n'envoie que haché, est ignoré.

use std::sync::Arc;

use axum::Json;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{Value, json};

use super::auth::Me;
use super::{ApiError, ApiResult, App};

/// Connexion : la garde a déjà vérifié le jeton.
pub(super) async fn authorize() -> Json<Value> {
    Json(json!({ "authorized": "OK" }))
}

#[derive(Deserialize)]
pub(super) struct Position {
    document: String,
    /// Numéro de page, en texte ; un livre sans pages fixes envoie un chemin.
    progress: String,
    #[serde(default)]
    device: String,
    #[serde(default)]
    device_id: String,
}

/// Enregistre une position. Un document inconnu reçoit aussi 200 : KOReader garde une position
/// refusée, la renvoie d'abord, et n'enverrait plus aucune des suivantes.
pub(super) async fn save(State(app): State<Arc<App>>, Me(me): Me, body: Bytes) -> ApiResult<Value> {
    let new: Position = serde_json::from_slice(&body)
        .map_err(|e| ApiError::new(StatusCode::BAD_REQUEST, "invalid_body", e.to_string()))?;
    if let Ok(page) = new.progress.parse() {
        let device = (new.device.as_str(), new.device_id.as_str());
        app.db
            .save_koreader_position(&me, &new.document, page, device)
            .await?;
    }
    Ok(Json(json!({ "document": new.document })))
}

/// Position du compte dans un document ; objet vide s'il n'y en a pas, comme l'attend KOReader.
pub(super) async fn position(
    State(app): State<Arc<App>>,
    Me(me): Me,
    Path(document): Path<String>,
) -> ApiResult<Value> {
    let Some(p) = app.db.koreader_position(&me, &document).await? else {
        return Ok(Json(json!({})));
    };
    let (device, device_id) = p
        .device
        .unwrap_or_else(|| ("Shiori".into(), "shiori".into()));
    Ok(Json(json!({
        "document": document,
        // Un nombre : KOReader le compare au sien sans conversion.
        "progress": p.page,
        "percentage": p.page as f64 / p.pages as f64,
        "device": device,
        "device_id": device_id,
        "timestamp": p.timestamp,
    })))
}
