//! What handlers take from a request.

use std::sync::Arc;

use axum::extract::{FromRequest, FromRequestParts, Request};
use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::{IntoResponse, Response};
use jiff::civil::Date;

use crate::model::days::{parse_day, today, week_start};
use crate::model::state::State;
use crate::views::{List, View, Week};
use crate::web::App;
use crate::web::http::{self, Input};

/// A signed-in user and their saved plan. Anyone else is sent to the login page.
pub(crate) struct CurrentUser {
    pub app: Arc<App>,
    pub state: State,
    /// Today in the browser's time zone.
    pub today: Date,
}

impl CurrentUser {
    /// The week a request is for, defaulting to the current one.
    pub(crate) fn week(&self, ctx: &ViewCtx) -> Week {
        let start = week_start(parse_day(&ctx.week).unwrap_or(self.today));
        Week {
            start,
            today: self.today,
        }
    }
}

impl FromRequestParts<Arc<App>> for CurrentUser {
    type Rejection = Response;

    #[tracing::instrument(name = "authenticate", skip_all)]
    async fn from_request_parts(
        parts: &mut Parts,
        app: &Arc<App>,
    ) -> Result<Self, Self::Rejection> {
        let login = || http::redirect(StatusCode::TEMPORARY_REDIRECT, "/login").into_response();
        let uid = http::cookie(&parts.headers, crate::db::session::COOKIE_NAME)
            .and_then(|value| app.sessions.open(&value).ok())
            .ok_or_else(login)?;
        // The browser writes its time zone URL-encoded.
        let zone = http::cookie(&parts.headers, "tz")
            .and_then(|v| http::path_unescape(&v))
            .unwrap_or_default();
        let mut state = app.db.state(&uid).await.map_err(|error| {
            tracing::info!(%error, "no state for the session");
            login()
        })?;
        state.dedupe_recipes();
        state.mark_favorites();

        let today = today(&zone);
        // Plans saved before days had dates are moved onto this week, once.
        if state.migrate_legacy_days(week_start(today))
            && let Err(error) = app.db.save_state(&state).await
        {
            tracing::warn!(%error, email = state.user.email, "failed to save migrated days");
        }
        Ok(CurrentUser {
            app: app.clone(),
            state,
            today,
        })
    }
}

/// Which page is showing. Every request from inside `#page` sends it, so an
/// action can answer with that page re-rendered.
#[derive(Default)]
pub(crate) struct ViewCtx {
    pub view: View,
    /// The selected recipe on the recipes page.
    pub sel: String,
    pub list: List,
    /// The Monday of the week shown, or empty for the current week.
    pub week: String,
}

impl ViewCtx {
    pub(crate) fn from_input(input: &Input) -> Self {
        let form = &input.form;
        ViewCtx {
            view: View::from_param(form.get("view")),
            sel: form.get("sel").into(),
            list: List::from_param(form.get("list")),
            week: form.get("week").into(),
        }
    }
}

impl<S: Send + Sync> FromRequest<S> for Input {
    type Rejection = std::convert::Infallible;

    async fn from_request(request: Request, _: &S) -> Result<Self, Self::Rejection> {
        Ok(Input::read(request).await)
    }
}
