use axum::{
    Json,
    extract::State,
    http::StatusCode,
};
use shared::ts;
use axum_extra::{TypedHeader, extract::CookieJar, headers::UserAgent};
use shared::{LoginRequest, Me, RegisterRequest, validate_email, validate_password, validate_username};

use crate::{
    AppState,
    auth::{AuthUser, limit, password, session},
    db::users::UserRow,
    error::{AppError, AppResult},
};

/// `POST /api/auth/register`: hesap oluşturur ve oturum açar.
pub async fn register(
    State(state): State<AppState>,
    jar: CookieJar,
    user_agent: Option<TypedHeader<UserAgent>>,
    Json(req): Json<RegisterRequest>,
) -> AppResult<(StatusCode, CookieJar, Json<Me>)> {
    let username = req.username.trim().to_owned();
    let email = req.email.trim().to_lowercase();
    validate_username(&username).map_err(|m| AppError::bad_request("invalid_username", m))?;
    validate_email(&email).map_err(|m| AppError::bad_request("invalid_email", m))?;
    validate_password(&req.password).map_err(|m| AppError::bad_request("invalid_password", m))?;

    let password_hash = password::hash(req.password).await?;

    let user: UserRow = sqlx::query_as(
        "INSERT INTO users (username, email, password_hash) VALUES ($1, $2, $3) RETURNING *",
    )
    .bind(&username)
    .bind(&email)
    .bind(password_hash)
    .fetch_one(&state.db)
    .await
    .map_err(|err| match err.as_database_error().and_then(|e| e.constraint()) {
        Some("users_username_key") => {
            AppError::conflict("username_taken", ts!("Bu kullanıcı adı zaten alınmış.", "This username is already taken."))
        }
        Some("users_email_key") => {
            AppError::conflict("email_taken", ts!("Bu e-posta adresiyle kayıtlı bir hesap var.", "An account with this email already exists."))
        }
        _ => AppError::from(err),
    })?;

    tracing::info!(user = %user.username, "yeni kullanıcı kaydoldu");
    let jar = start_session(&state, jar, &user, user_agent).await?;
    Ok((StatusCode::CREATED, jar, Json(user.to_me())))
}

/// `POST /api/auth/login`: kullanıcı adı ya da e-posta + şifre ile giriş.
pub async fn login(
    State(state): State<AppState>,
    jar: CookieJar,
    user_agent: Option<TypedHeader<UserAgent>>,
    Json(req): Json<LoginRequest>,
) -> AppResult<(CookieJar, Json<Me>)> {
    // Kullanıcı yoksa da şifre yanlışsa da aynı mesaj: hangi hesapların
    // var olduğu dışarıdan anlaşılmasın.
    let invalid = || AppError::new(
        StatusCode::UNAUTHORIZED,
        "invalid_credentials",
        ts!("Kullanıcı adı, e-posta ya da şifre hatalı.", "Wrong username, email or password."),
    );

    // Denemeler hesaba göre sayılır (kullanıcı adı ve e-posta aynı sayaca gider).
    let found = UserRow::find_by_login(&state.db, req.login.trim()).await?;
    let key = match &found {
        Some(u) => u.id.to_string(),
        None => req.login.trim().to_lowercase(),
    };
    limit::check(&key)?;
    let Some(user) = found else {
        limit::failed(&key);
        return Err(invalid());
    };
    if !password::verify(req.password, user.password_hash.clone()).await? {
        limit::failed(&key);
        return Err(invalid());
    }
    limit::succeeded(&key);
    if user.suspended_at.is_some() {
        return Err(AppError::forbidden(ts!("Hesabın yönetici tarafından askıya alındı.", "Your account has been suspended by an administrator.")));
    }

    let jar = start_session(&state, jar, &user, user_agent).await?;
    Ok((jar, Json(user.to_me())))
}

/// `POST /api/auth/logout`: bu cihazdaki oturumu kapatır.
pub async fn logout(
    State(state): State<AppState>,
    auth: AuthUser,
    jar: CookieJar,
) -> AppResult<(CookieJar, StatusCode)> {
    session::delete(&state.db, auth.session_id).await?;
    // Bu oturumla açılmış WebSocket bağlantıları da kapansın (başka sekmeler dahil).
    // Bağlantılar kapanınca, son bağlantıysa çevrimdışı durumu kendiliğinden yayınlanır.
    state.hub.close_session(auth.user.id, auth.session_id);
    Ok((jar.remove(session::removal_cookie()), StatusCode::NO_CONTENT))
}

async fn start_session(
    state: &AppState,
    jar: CookieJar,
    user: &UserRow,
    user_agent: Option<TypedHeader<UserAgent>>,
) -> AppResult<CookieJar> {
    let device = user_agent.map(|TypedHeader(ua)| ua.as_str().chars().take(200).collect());
    let token = session::create(&state.db, user.id, device).await?;
    Ok(jar.add(session::cookie(token, state.config.cookie_secure)))
}

