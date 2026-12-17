//! Installation, connexion, déconnexion et garde de session (phase 7, lot 7.3).
//!
//! - Navigateur : cookie `shiori_session` `HttpOnly`, `SameSite=Lax`, `Secure` derrière un proxy
//!   HTTPS. Application native (`"client": "app"`) : le même jeton, renvoyé dans la réponse et
//!   présenté en `Authorization: Bearer`.
//! - Toute route `/api` exige une session, sauf [`PUBLIC`]. L'interface (hors `/api`) reste
//!   servie : elle affiche elle-même la page de connexion.
//! - Connexion : essais ratés comptés par nom depuis une adresse, par adresse, et par nom toutes
//!   adresses confondues (seuil haut, pause courte : un inconnu ne peut pas bloquer un compte) ;
//!   au-delà d'un seuil, pause qui double à chaque échec (429 `rate_limited` avec `Retry-After`),
//!   sans même calculer le hash.
//! - Double authentification (lot 7.5) : un mot de passe juste ne donne qu'un défi de 5 minutes ;
//!   la session s'ouvre avec le code (`/api/auth/totp`), compté dans la même limite d'essais.

use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use axum::Json;
use axum::extract::rejection::JsonRejection;
use axum::extract::{ConnectInfo, FromRequestParts, Request, State};
use axum::http::request::Parts;
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use serde::{Deserialize, Serialize};
use shiori_db::{AccountError, Role, SESSION_SECONDS, Session, User, Viewer};
use tokio::sync::Semaphore;

use super::{ApiError, App, invalid_body};

/// Routes ouvertes sans session, avec celles des liens d'invitation (`/api/auth/invite/…`).
const PUBLIC: [&str; 6] = [
    "/api/health",
    "/api/auth/state",
    "/api/auth/setup",
    "/api/auth/login",
    "/api/auth/totp",
    "/api/auth/logout",
];
/// Routes permises avec un mot de passe provisoire : de quoi le changer.
const MUST_CHANGE_OPEN: [&str; 2] = ["/api/me", "/api/me/password"];
const COOKIE: &str = "shiori_session";
/// Essais ratés tolérés avant la première pause : pour un nom depuis une adresse, pour une
/// adresse (plusieurs personnes peuvent partager une adresse, derrière une box), et pour un nom
/// depuis partout (essais répartis sur beaucoup d'adresses).
const FREE_PER_NAME: u32 = 5;
const FREE_PER_ADDRESS: u32 = 20;
const FREE_PER_NAME_ANYWHERE: u32 = 50;
const MAX_PAUSE: Duration = Duration::from_secs(15 * 60);
/// Pause la plus longue du compteur par nom toutes adresses confondues : quelqu'un qui se trompe
/// exprès sur votre nom ne vous fait pas attendre plus d'une minute.
const MAX_PAUSE_ANYWHERE: Duration = Duration::from_secs(60);
/// Un compteur sans échec depuis ce délai repart de zéro : quelques fautes de frappe par mois
/// ne finissent pas par bloquer une adresse partagée (la pause la plus longue est bien plus courte).
const FORGET: Duration = Duration::from_secs(3600);
/// Durée d'un défi de connexion (mot de passe juste, code attendu).
const CHALLENGE: Duration = Duration::from_secs(5 * 60);

/// Un compteur d'essais ratés : sa clé, les essais libres, la pause la plus longue, et s'il
/// repart de zéro après une connexion réussie (pas celui d'une adresse partagée).
#[derive(Clone)]
pub(super) struct Limit {
    key: String,
    free: u32,
    max: Duration,
    reset: bool,
}

/// Clé du compteur d'un nom de compte, la même pour la connexion et les vérifications du compte.
fn name_key(username: &str) -> String {
    format!("nom:{}", username.to_lowercase())
}

/// Compteur du compte connecté (mot de passe ou code exigé avant un changement sensible).
fn own_limit(user: &User) -> [Limit; 1] {
    [Limit {
        key: name_key(&user.username),
        free: FREE_PER_NAME,
        max: MAX_PAUSE,
        reset: true,
    }]
}

/// Compteurs d'une connexion : nom depuis cette adresse, adresse, nom depuis partout.
fn login_limits(username: &str, address: &str) -> [Limit; 3] {
    let name = name_key(username);
    [
        Limit {
            key: format!("{name}@{address}"),
            free: FREE_PER_NAME,
            max: MAX_PAUSE,
            reset: true,
        },
        Limit {
            key: format!("adresse:{address}"),
            free: FREE_PER_ADDRESS,
            max: MAX_PAUSE,
            reset: false,
        },
        Limit {
            key: name,
            free: FREE_PER_NAME_ANYWHERE,
            max: MAX_PAUSE_ANYWHERE,
            reset: true,
        },
    ]
}

/// Compteur d'une adresse seule (lien d'invitation : pas encore de nom de compte).
pub(super) fn address_limit(address: &str) -> [Limit; 1] {
    [Limit {
        key: format!("adresse:{address}"),
        free: FREE_PER_ADDRESS,
        max: MAX_PAUSE,
        reset: false,
    }]
}

/// Mot de passe juste, second facteur attendu.
struct Challenge {
    user_id: i64,
    client: Client,
    limits: [Limit; 3],
    at: Instant,
}

/// État de l'authentification, partagé par les requêtes.
pub(crate) struct Guard {
    /// Jeton d'installation (Q46) : affiché dans la console, exigé pour créer le premier compte.
    setup_token: String,
    failures: Mutex<HashMap<String, (u32, Instant)>>,
    challenges: Mutex<HashMap<String, Challenge>>,
    /// Argon2 prend ~20 Mio et des dizaines de ms par essai : peu de calculs à la fois.
    pub(super) hashing: Semaphore,
    /// Reverse proxies dont on croit `X-Forwarded-For` ; vide : toute adresse locale ou privée.
    pub(crate) trusted_proxies: Vec<IpAddr>,
}

impl Guard {
    pub(crate) fn new() -> Self {
        Self {
            setup_token: shiori_db::temporary_password(),
            failures: Mutex::default(),
            challenges: Mutex::default(),
            hashing: Semaphore::new(2),
            trusted_proxies: Vec::new(),
        }
    }

    pub(crate) fn setup_token(&self) -> &str {
        &self.setup_token
    }

    /// Temps restant avant le prochain essai permis pour l'un de ces compteurs, s'il y en a.
    pub(super) fn paused(&self, limits: &[Limit]) -> Option<Duration> {
        let failures = self.failures.lock().unwrap_or_else(PoisonError::into_inner);
        limits
            .iter()
            .filter_map(|limit| {
                let &(count, last) = failures.get(&limit.key)?;
                let pause = count.checked_sub(limit.free).filter(|n| *n > 0)?;
                let pause = Duration::from_secs(1u64 << pause.min(10)).min(limit.max);
                pause.checked_sub(last.elapsed())
            })
            .max()
    }

    pub(super) fn failed(&self, limits: &[Limit]) {
        self.failed_at(limits, Instant::now());
    }

    fn failed_at(&self, limits: &[Limit], now: Instant) {
        let mut failures = self.failures.lock().unwrap_or_else(PoisonError::into_inner);
        // Des noms inventés par milliers ne doivent pas faire grossir la table sans fin.
        if failures.len() > 10_000 {
            failures.retain(|_, (_, last)| last.elapsed() < MAX_PAUSE);
        }
        for limit in limits {
            let entry = failures.entry(limit.key.clone()).or_insert((0, now));
            let count = match now.saturating_duration_since(entry.1) > FORGET {
                true => 1,
                false => entry.0.saturating_add(1),
            };
            *entry = (count, now);
        }
    }

    /// Défi de connexion, valable [`CHALLENGE`] ; les défis périmés partent au passage.
    fn challenge(&self, challenge: Challenge) -> String {
        let token = shiori_db::temporary_password();
        let mut challenges = self
            .challenges
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        challenges.retain(|_, c| c.at.elapsed() < CHALLENGE);
        challenges.insert(token.clone(), challenge);
        token
    }

    /// Remet un défi sorti pour vérification (code faux) : il garde son heure de départ.
    fn put_back(&self, token: String, challenge: Challenge) {
        let mut challenges = self
            .challenges
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        challenges.insert(token, challenge);
    }

    fn succeeded(&self, limits: &[Limit]) {
        let mut failures = self.failures.lock().unwrap_or_else(PoisonError::into_inner);
        for limit in limits.iter().filter(|l| l.reset) {
            failures.remove(&limit.key);
        }
    }
}

/// Adresse du client : celle de la connexion ou, si elle vient d'un reverse proxy, celle que ce
/// proxy a ajoutée à la fin de `X-Forwarded-For`, en remontant la liste tant que l'adresse lue
/// est encore celle d'un proxy (Cloudflare Tunnel puis Nginx Proxy Manager, par exemple). Proxy :
/// l'un de `trusted` s'il y en a, sinon toute adresse locale ou privée (un client du réseau local
/// peut alors s'inventer une adresse).
pub(super) fn client_address(
    peer: Option<SocketAddr>,
    headers: &HeaderMap,
    trusted: &[IpAddr],
) -> String {
    let proxy = |ip: IpAddr| match (trusted.is_empty(), ip) {
        (false, ip) => trusted.contains(&ip.to_canonical()),
        (true, IpAddr::V4(v4)) => v4.is_loopback() || v4.is_private(),
        (true, IpAddr::V6(v6)) => v6.is_loopback() || v6.is_unique_local(),
    };
    let mut hops = headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .into_iter()
        .flat_map(|v| v.rsplit(','))
        .map(|hop| hop.trim().parse::<IpAddr>().ok());
    let Some(mut ip) = peer.map(|p| p.ip()) else {
        return "inconnue".into();
    };
    // Une adresse illisible arrête la remontée : on garde le dernier proxy.
    while proxy(ip)
        && let Some(Some(next)) = hops.next()
    {
        ip = next;
    }
    ip.to_string()
}

/// Jeton présenté : `Authorization: Bearer`, sinon le cookie. Le booléen dit s'il vient du cookie.
fn presented_token(headers: &HeaderMap) -> Option<(String, bool)> {
    let bearer = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "));
    if let Some(token) = bearer {
        return Some((token.trim().to_owned(), false));
    }
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .find_map(|c| c.trim().strip_prefix(COOKIE)?.strip_prefix('='))
        .map(|token| (token.to_owned(), true))
}

/// Le catalogue OPDS : seul endroit où un jeton d'API est accepté en `Basic`.
fn is_opds(path: &str) -> bool {
    path == "/api/opds" || path.starts_with("/api/opds/")
}

/// Jeton d'API du catalogue OPDS : mot de passe `Basic` (nom libre), ou `Bearer`. Jamais le
/// cookie ni une session.
fn opds_token(headers: &HeaderMap) -> Option<(String, bool)> {
    let value = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let (scheme, credentials) = value.split_once(' ')?;
    let token = if scheme.eq_ignore_ascii_case("basic") {
        let decoded = BASE64_STANDARD.decode(credentials.trim()).ok()?;
        let (_, password) = std::str::from_utf8(&decoded).ok()?.split_once(':')?;
        password.trim().to_owned()
    } else {
        presented_token(headers)?.0
    };
    token
        .starts_with(API_TOKEN_PREFIX)
        .then_some((token, false))
}

/// Jeton d'API présenté par une autre application dans un en-tête à elle : le nom d'utilisateur de
/// KOReader (seul champ qu'il envoie tel quel), la clé d'API de l'extension Komga de Mihon. Jamais
/// le cookie ni une session.
fn api_token_in(headers: &HeaderMap, name: &str) -> Option<(String, bool)> {
    let token = headers.get(name)?.to_str().ok()?.trim();
    token
        .starts_with(API_TOKEN_PREFIX)
        .then(|| (token.to_owned(), false))
}

fn cookie(headers: &HeaderMap, token: &str, max_age: u64) -> HeaderValue {
    // Derrière un reverse proxy HTTPS, le cookie ne doit jamais repartir en clair.
    let https = headers
        .get("x-forwarded-proto")
        .is_some_and(|v| v.as_bytes().eq_ignore_ascii_case(b"https"));
    let secure = if https { "; Secure" } else { "" };
    let value =
        format!("{COOKIE}={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age={max_age}{secure}");
    HeaderValue::from_str(&value).expect("jeton hexadécimal")
}

/// Exige une session valide sur `/api` (sauf [`PUBLIC`]) et la donne aux routes ; renvoie le
/// cookie quand la session vient d'être prolongée, pour qu'il ne périme pas avant elle.
pub(crate) async fn require_session(
    State(app): State<Arc<App>>,
    mut request: Request,
    next: Next,
) -> Response {
    let path = request.uri().path().to_owned();
    if !path.starts_with("/api/")
        || PUBLIC.contains(&path.as_str())
        || path.starts_with("/api/auth/invite/")
    {
        return next.run(request).await;
    }
    let opds = is_opds(&path);
    let presented = if opds {
        opds_token(request.headers())
    } else if path.starts_with("/api/koreader/") {
        api_token_in(request.headers(), "x-auth-user")
    } else if path.starts_with("/api/komga/") {
        api_token_in(request.headers(), "x-api-key")
    } else {
        presented_token(request.headers())
    };
    // `WWW-Authenticate` pour OPDS seulement : ailleurs, le navigateur ouvrirait sa propre fenêtre
    // de connexion par-dessus l'interface.
    let refused = || {
        let mut response = unauthenticated().into_response();
        if opds {
            response.headers_mut().insert(
                header::WWW_AUTHENTICATE,
                HeaderValue::from_static("Basic realm=\"Shiori\", charset=\"UTF-8\""),
            );
        }
        response
    };
    // Jeton d'API (lot 7.6) : jamais par le cookie, droits réduits.
    if let Some((token, false)) = &presented
        && token.starts_with(API_TOKEN_PREFIX)
    {
        let user = match app.db.token_user(token).await {
            Ok(Some(user)) => user,
            Ok(None) => return refused(),
            Err(e) => return ApiError::from(e).into_response(),
        };
        if !token_allows(request.method(), &path) {
            return ApiError::new(
                StatusCode::FORBIDDEN,
                "token_forbidden",
                "un jeton d'API ne permet que la lecture et la progression",
            )
            .into_response();
        }
        if user.must_change_password {
            return password_change_required().into_response();
        }
        // Jamais administrateur, même le jeton d'un administrateur : un jeton volé ne prend pas
        // l'instance (l'extracteur `Admin` refuse). Les bibliothèques visibles restent celles
        // du compte, lues en base.
        let user = User {
            role: Role::Reader,
            ..user
        };
        request.extensions_mut().insert(Session {
            id: 0,
            user,
            renewed: false,
        });
        return next.run(request).await;
    }
    let session = match presented {
        Some((token, from_cookie)) => match app.db.session_user(&token).await {
            Ok(Some(session)) => Some((session, token, from_cookie)),
            Ok(None) => None,
            Err(e) => return ApiError::from(e).into_response(),
        },
        None => None,
    };
    let Some((session, token, from_cookie)) = session else {
        return refused();
    };
    // Mot de passe provisoire (Q45) : rien d'autre tant qu'il n'est pas changé.
    if session.user.must_change_password && !MUST_CHANGE_OPEN.contains(&path.as_str()) {
        return password_change_required().into_response();
    }
    let renew = (session.renewed && from_cookie)
        .then(|| cookie(request.headers(), &token, SESSION_SECONDS));
    request.extensions_mut().insert(session);
    let mut response = next.run(request).await;
    if let Some(cookie) = renew {
        response.headers_mut().append(header::SET_COOKIE, cookie);
    }
    response
}

fn password_change_required() -> ApiError {
    ApiError::new(
        StatusCode::FORBIDDEN,
        "password_change_required",
        "mot de passe provisoire : le changer d'abord",
    )
}

/// Préfixe des jetons d'API (`shiori_db::Db::create_token`) ; ceux des sessions : `shiori_s_`.
const API_TOKEN_PREFIX: &str = "shiori_t_";

/// Ce qu'un jeton d'API peut faire (Q43) : lire, et envoyer la progression d'un tome. Jamais le
/// compte (`/api/me`), l'administration, ni aucune autre écriture.
fn token_allows(method: &Method, path: &str) -> bool {
    let private = path.starts_with("/api/me") || path.starts_with("/api/admin");
    let progress = path
        .strip_prefix("/api/volumes/")
        .and_then(|rest| rest.strip_suffix("/progress"))
        .is_some_and(|id| !id.is_empty() && !id.contains('/'));
    match *method {
        Method::GET | Method::HEAD => !private,
        Method::PUT => {
            progress
                || path == "/api/koreader/syncs/progress"
                || (path.starts_with("/api/komga/") && path.ends_with("/read-progress/tachiyomi"))
        }
        // Une recherche, rien n'est écrit.
        Method::POST => path == "/api/komga/api/v1/series/list",
        _ => false,
    }
}

fn unauthenticated() -> ApiError {
    ApiError::new(
        StatusCode::UNAUTHORIZED,
        "unauthenticated",
        "connexion requise",
    )
}

/// Lecteur de la requête (compte de la session et sa langue), pour les routes dont la réponse
/// dépend du compte : progression, réglages, titres.
pub(crate) struct Me(pub(crate) Viewer);

impl FromRequestParts<Arc<App>> for Me {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, app: &Arc<App>) -> Result<Self, ApiError> {
        let session = parts
            .extensions
            .get::<Session>()
            .ok_or_else(unauthenticated)?;
        Ok(Me(app.db.viewer(session.user.id).await?))
    }
}

/// Route réservée à l'administrateur : 403 `forbidden` pour un lecteur.
pub(crate) struct Admin;

impl FromRequestParts<Arc<App>> for Admin {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, _: &Arc<App>) -> Result<Self, ApiError> {
        let session = parts
            .extensions
            .get::<Session>()
            .ok_or_else(unauthenticated)?;
        match session.user.role {
            Role::Admin => Ok(Admin),
            Role::Reader => Err(ApiError::new(
                StatusCode::FORBIDDEN,
                "forbidden",
                "réservé à l'administrateur",
            )),
        }
    }
}

impl From<AccountError> for ApiError {
    fn from(e: AccountError) -> Self {
        let (status, code) = match &e {
            AccountError::InvalidName => (StatusCode::BAD_REQUEST, "invalid_username"),
            AccountError::WeakPassword => (StatusCode::BAD_REQUEST, "weak_password"),
            AccountError::NameTaken(_) => (StatusCode::CONFLICT, "name_taken"),
            AccountError::UnknownUser(_) => (StatusCode::NOT_FOUND, "not_found"),
            AccountError::LastAdmin => (StatusCode::CONFLICT, "last_admin"),
            AccountError::Db(_) => (StatusCode::INTERNAL_SERVER_ERROR, "internal"),
        };
        if status.is_server_error() {
            tracing::error!("erreur de base : {e}");
            return Self::new(status, code, "erreur interne");
        }
        Self::new(status, code, e.to_string())
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Client {
    /// Cookie : le jeton n'est jamais lisible par le JavaScript de la page.
    #[default]
    Browser,
    /// Jeton dans la réponse, pour une application native (`Authorization: Bearer`).
    App,
}

#[derive(Deserialize)]
pub(crate) struct Credentials {
    username: String,
    password: String,
    #[serde(default)]
    client: Client,
}

#[derive(Deserialize)]
pub(crate) struct Setup {
    token: String,
    username: String,
    password: String,
    #[serde(default)]
    client: Client,
}

#[derive(Serialize)]
struct SignedIn {
    user: User,
    #[serde(skip_serializing_if = "Option::is_none")]
    token: Option<String>,
}

#[derive(Serialize)]
pub(crate) struct AuthState {
    /// Aucun compte : l'interface montre la page d'installation.
    setup_required: bool,
    user: Option<User>,
}

/// 429 `rate_limited`, avec `Retry-After` en secondes.
pub(super) fn rate_limited(wait: Duration) -> ApiError {
    let seconds = wait.as_secs() + 1;
    ApiError::new(
        StatusCode::TOO_MANY_REQUESTS,
        "rate_limited",
        format!("trop d'essais : réessayer dans {seconds} s"),
    )
    .retry_after(seconds)
}

/// Ouvre une session et la remet au client : cookie, ou jeton dans la réponse.
pub(super) async fn sign_in(
    app: &App,
    headers: &HeaderMap,
    user: User,
    client: Client,
) -> Result<Response, ApiError> {
    let label: String = headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("appareil inconnu")
        .chars()
        .take(200)
        .collect();
    let session = app.db.create_session(user.id, &label).await?;
    Ok(match client {
        Client::App => Json(SignedIn {
            user,
            token: Some(session.token),
        })
        .into_response(),
        Client::Browser => {
            let cookie = cookie(headers, &session.token, SESSION_SECONDS);
            let body = Json(SignedIn { user, token: None });
            ([(header::SET_COOKIE, cookie)], body).into_response()
        }
    })
}

pub(crate) async fn state(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
) -> Result<Json<AuthState>, ApiError> {
    let user = match presented_token(&headers) {
        Some((token, _)) => app.db.session_user(&token).await?.map(|s| s.user),
        None => None,
    };
    Ok(Json(AuthState {
        setup_required: app.db.users().await?.is_empty(),
        user,
    }))
}

/// Comparaison en temps constant : la durée ne dit pas combien de caractères sont justes.
fn same_secret(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0, |acc, (x, y)| acc | (x ^ y))
            == 0
}

pub(crate) async fn setup(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    body: Result<Json<Setup>, JsonRejection>,
) -> Result<Response, ApiError> {
    let Json(setup) = body.map_err(invalid_body)?;
    if !same_secret(setup.token.trim(), app.auth.setup_token()) {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "invalid_setup_token",
            "jeton d'installation incorrect (voir la console de Shiori)",
        ));
    }
    let user = app
        .db
        .create_first_admin(&setup.username, &setup.password)
        .await?
        .ok_or_else(|| {
            ApiError::new(
                StatusCode::CONFLICT,
                "already_set_up",
                "un compte existe déjà : se connecter",
            )
        })?;
    sign_in(&app, &headers, user, setup.client).await
}

pub(crate) async fn login(
    State(app): State<Arc<App>>,
    peer: Option<axum::Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    body: Result<Json<Credentials>, JsonRejection>,
) -> Result<Response, ApiError> {
    let Json(credentials) = body.map_err(invalid_body)?;
    let peer = peer.map(|axum::Extension(ConnectInfo(addr))| addr);
    let address = client_address(peer, &headers, &app.auth.trusted_proxies);
    let limits = login_limits(&credentials.username, &address);
    let (username, password) = (credentials.username.clone(), credentials.password);
    let user = limited(&app, limits.to_vec(), move |app| async move {
        app.db.check_password(&username, &password).await
    })
    .await?;
    let Some(user) = user else {
        return Err(ApiError::new(
            StatusCode::UNAUTHORIZED,
            "invalid_credentials",
            "identifiants incorrects",
        ));
    };
    if app.db.totp_enabled(user.id).await? {
        // Le nom n'est libéré qu'avec le code : ses échecs comptent encore.
        let challenge = app.auth.challenge(Challenge {
            user_id: user.id,
            client: credentials.client,
            limits,
            at: Instant::now(),
        });
        return Ok(Json(TotpRequired {
            totp_required: true,
            challenge,
        })
        .into_response());
    }
    app.auth.succeeded(&limits);
    sign_in(&app, &headers, user, credentials.client).await
}

#[derive(Serialize)]
struct TotpRequired {
    totp_required: bool,
    challenge: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SecondFactor {
    challenge: String,
    code: String,
}

/// Second facteur de la connexion : code TOTP ou code de secours, sous la limite d'essais.
pub(crate) async fn second_factor(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    body: Result<Json<SecondFactor>, JsonRejection>,
) -> Result<Response, ApiError> {
    let Json(answer) = body.map_err(invalid_body)?;
    // Sorti de la table le temps de la vérification : une requête simultanée sur le même défi ne
    // le trouve pas et ne consomme aucun code (un code de secours ne sert qu'une fois).
    let taken = app
        .auth
        .challenges
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .remove(&answer.challenge)
        .filter(|c| c.at.elapsed() < CHALLENGE);
    let Some(challenge) = taken else {
        return Err(ApiError::new(
            StatusCode::UNAUTHORIZED,
            "challenge_expired",
            "délai dépassé : se reconnecter",
        ));
    };
    if let Some(wait) = app.auth.paused(&challenge.limits) {
        app.auth.put_back(answer.challenge, challenge);
        return Err(rate_limited(wait));
    }
    let checked = app
        .db
        .check_second_factor(challenge.user_id, &answer.code)
        .await;
    if !matches!(checked, Ok(true)) {
        // Faute de frappe ou erreur passagère : le défi reste, sans se reconnecter.
        let limits = challenge.limits.clone();
        app.auth.put_back(answer.challenge, challenge);
        checked?;
        app.auth.failed(&limits);
        return Err(ApiError::new(
            StatusCode::UNAUTHORIZED,
            "invalid_code",
            "code incorrect",
        ));
    }
    // Désactivé entre le mot de passe et le code : pas de session.
    let Some(user) = app
        .db
        .user_by_id(challenge.user_id)
        .await?
        .filter(|u| !u.disabled)
    else {
        return Err(unauthenticated());
    };
    app.auth.succeeded(&challenge.limits);
    sign_in(&app, &headers, user, challenge.client).await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PasswordChange {
    current: String,
    new: String,
}

/// Change son mot de passe (obligatoire après un mot de passe provisoire) : l'ancien est
/// exigé, sous la même limite d'essais que la connexion (une session volée ne doit pas
/// permettre de le deviner). Les autres appareils sont déconnectés.
pub(crate) async fn change_password(
    State(app): State<Arc<App>>,
    axum::Extension(session): axum::Extension<Session>,
    body: Result<Json<PasswordChange>, JsonRejection>,
) -> Result<StatusCode, ApiError> {
    let Json(change) = body.map_err(invalid_body)?;
    check_own_password(&app, &session.user, &change.current).await?;
    app.db
        .set_password(&session.user.username, &change.new, false, Some(session.id))
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Mot de passe du compte connecté, exigé avant un changement sensible ; sous la limite
/// d'essais de la connexion (une session volée ne doit pas permettre de le deviner).
pub(crate) async fn check_own_password(
    app: &Arc<App>,
    user: &User,
    password: &str,
) -> Result<(), ApiError> {
    let limits = own_limit(user);
    let (username, password) = (user.username.clone(), password.to_owned());
    let checked = limited(app, limits.to_vec(), move |app| async move {
        app.db.check_password(&username, &password).await
    })
    .await?;
    if checked.is_none() {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "wrong_password",
            "mot de passe actuel incorrect",
        ));
    }
    app.auth.succeeded(&limits);
    Ok(())
}

/// Code de double authentification du compte connecté (TOTP ou secours), exigé pour la
/// retirer ; même limite d'essais que le mot de passe. Un bon code ne remet pas le compteur à
/// zéro : seul le mot de passe vérifié ensuite le fait.
pub(crate) async fn check_own_code(
    app: &Arc<App>,
    user: &User,
    code: &str,
) -> Result<(), ApiError> {
    let (id, code) = (user.id, code.to_owned());
    let checked = limited(app, own_limit(user).to_vec(), move |app| async move {
        Ok::<_, shiori_db::Error>(app.db.check_second_factor(id, &code).await?.then_some(()))
    })
    .await?;
    if checked.is_none() {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "invalid_code",
            "code incorrect",
        ));
    }
    Ok(())
}

/// Vérification sous la limite d'essais `limits` : `check` rend `None` pour un essai raté, qui
/// compte. La pause est relue une fois la place du sémaphore obtenue (des essais simultanés ne
/// passent pas tous avant le premier échec), et le tout tourne dans sa propre tâche : un client
/// qui coupe la connexion ne libère pas la place avant la fin du calcul, et son échec compte.
pub(super) async fn limited<T, E, F>(
    app: &Arc<App>,
    limits: Vec<Limit>,
    check: impl FnOnce(Arc<App>) -> F + Send + 'static,
) -> Result<Option<T>, ApiError>
where
    T: Send + 'static,
    E: Into<ApiError> + Send + 'static,
    F: Future<Output = Result<Option<T>, E>> + Send + 'static,
{
    let app = app.clone();
    tokio::spawn(async move {
        let _permit = app
            .auth
            .hashing
            .acquire()
            .await
            .expect("sémaphore jamais fermé");
        if let Some(wait) = app.auth.paused(&limits) {
            return Err(rate_limited(wait));
        }
        let checked = check(app.clone()).await.map_err(Into::into)?;
        if checked.is_none() {
            app.auth.failed(&limits);
        }
        Ok(checked)
    })
    .await
    .map_err(|e| {
        tracing::error!("vérification interrompue : {e}");
        ApiError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal",
            "erreur interne",
        )
    })?
}

/// Ferme la session présentée et efface le cookie ; répond 204 même sans session.
pub(crate) async fn logout(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    if let Some((token, _)) = presented_token(&headers) {
        app.db.end_session(&token).await?;
    }
    let clear = cookie(&headers, "", 0);
    Ok((StatusCode::NO_CONTENT, [(header::SET_COOKIE, clear)]).into_response())
}

#[cfg(test)]
mod tests;
