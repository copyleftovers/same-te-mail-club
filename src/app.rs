use crate::i18n::i18n::{Locale, td, td_string};
use leptos::prelude::*;
use leptos_meta::{MetaTags, Stylesheet, Title, provide_meta_context};
use leptos_router::{
    StaticSegment,
    components::{Route, Router, Routes},
};
use leptos_use::use_preferred_dark;

use crate::{
    admin::page::AdminPage,
    components::toast::{Toast, provide_toast_context},
    pages::{
        home::HomePage,
        login::{LoginPage, Logout},
        onboarding::OnboardingPage,
    },
};

// ── Server function ───────────────────────────────────────────────────────────

/// Get the current user from the session cookie.
///
/// Returns `None` if no valid session exists or the user is inactive.
/// Used by components for route-level auth guards.
#[server]
pub async fn get_current_user() -> Result<Option<crate::types::CurrentUser>, ServerFnError> {
    use crate::auth;

    match auth::require_auth().await {
        Ok((_pool, user)) => Ok(Some(user)),
        Err(_) => Ok(None),
    }
}

// ── Shell ─────────────────────────────────────────────────────────────────────

pub fn shell(options: LeptosOptions) -> impl IntoView {
    view! {
        <!DOCTYPE html>
        <html lang="uk">
            <head>
                <meta charset="utf-8" />
                <meta name="viewport" content="width=device-width, initial-scale=1.0, viewport-fit=cover, user-scalable=yes" />
                // WARNING: theme-color can't consume CSS var() — mirror by hand if
                // --color-brand-orange / --color-brand-black change in style/tokens.css.
                <meta name="theme-color" content="#E22A12" media="(prefers-color-scheme: light)" />
                <meta name="theme-color" content="#161616" media="(prefers-color-scheme: dark)" />
                <meta name="apple-mobile-web-app-status-bar-style" content="black-translucent" />
                <link rel="manifest" href="/manifest.json" />
                <AutoReload options=options.clone() />
                <HydrationScripts options />
                <MetaTags />
                <link rel="icon" href="/favicon.svg" type="image/svg+xml" />
            </head>
            <body>
                <App />
            </body>
        </html>
    }
}

// ── App ───────────────────────────────────────────────────────────────────────

#[component]
pub fn App() -> impl IntoView {
    provide_meta_context();
    // Single-locale app (uk only, no runtime switching): translations use td!/td_string!
    // with a fixed Locale::uk rather than a reactive I18nContext. The reactive context's
    // isomorphic cookie-sync effect (leptos_i18n 0.6.1) raced per-request SSR scope
    // disposal under concurrent load; this app has no use for the machinery it exists
    // for, so it's removed rather than patched. See orchestration_log/recon/2026-07-29/.

    // Fetch current user once at app load — used for all auth guards
    // Create a logout action at the app level so its version can trigger refetches
    let logout_action = ServerAction::<Logout>::new();
    let current_user = Resource::new(
        move || logout_action.version().get(),
        |_| get_current_user(),
    );

    provide_context(logout_action);
    provide_context(current_user);

    // Provide toast context — used for success feedback across the app
    provide_toast_context();

    view! {
        <Stylesheet id="leptos" href="/pkg/samete.css" />
        <Title text=td_string!(Locale::uk, app_title) />

        <Router>
            <div class="flex min-h-dvh flex-col">
                <Header />
                <Toast />
                <main class="flex-1">
                    <Routes fallback=move || view! {
                        <div class="page-frame" data-testid="not-found">
                            <div class="prose-page">
                                <div class="empty-state">
                                    <h1 class="empty-state-headline">{td!(Locale::uk, app_not_found)}</h1>
                                    <p class="empty-state-body">{td!(Locale::uk, not_found_body)}</p>
                                    <a href="/" class="btn">{td!(Locale::uk, not_found_home_link)}</a>
                                </div>
                            </div>
                        </div>
                    }>
                    <Route path=StaticSegment("login") view=LoginPage />
                    <Route
                        path=StaticSegment("onboarding")
                        view=move || {
                            view! {
                                <AuthGuard require_onboarded=false>
                                    <OnboardingPage />
                                </AuthGuard>
                            }
                        }
                    />
                    <Route
                        path=StaticSegment("")
                        view=move || {
                            view! {
                                <AuthGuard require_onboarded=true>
                                    <HomePage />
                                </AuthGuard>
                            }
                        }
                    />
                    // Unified admin page — single route, all admin functionality.
                    // Sub-routes (/admin/season, /admin/participants, /admin/assignments,
                    // /admin/sms) have been removed; content is now phase-aware on /admin.
                    <Route
                        path=StaticSegment("admin")
                        view=move || {
                            view! {
                                <AdminGuard>
                                    <AdminPage />
                                </AdminGuard>
                            }
                        }
                    />
                    </Routes>
                </main>
            </div>
        </Router>
    }
}

// ── Header ────────────────────────────────────────────────────────────────────

/// App header with dark-mode–aware logo and admin nav.
///
/// One inline nav affordance at every viewport — no drawer, no breakpoint
/// gate. `HeaderNav` (logo + admin link + logout pill) fits inside 375px.
#[component]
fn Header() -> impl IntoView {
    let is_dark = use_preferred_dark();

    view! {
        <header class="app-header">
            <a href="/">
                <img
                    src=move || {
                        if is_dark.get() {
                            "/same_te_mark_white.svg"
                        } else {
                            "/same_te_mark_orange.svg"
                        }
                    }
                    alt="Саме Те"
                    class="w-auto max-w-full"
                />
            </a>
            <HeaderNav />
        </header>
    }
}

// ── Header nav ────────────────────────────────────────────────────────────────

/// Renders logout button (and admin link for admin users on non-admin pages).
///
/// Must be rendered inside `<Router>` so `use_location` has context.
#[component]
fn HeaderNav() -> impl IntoView {
    use crate::hooks::use_hydrated;
    let pathname = leptos_router::hooks::use_location().pathname;
    let hydrated = use_hydrated();
    let logout_action =
        use_context::<ServerAction<Logout>>().expect("logout action must be provided");

    let show_nav = move || pathname.get() != "/login" && pathname.get() != "/onboarding";
    let is_admin_page = move || pathname.get().starts_with("/admin");
    let current_user =
        use_context::<Resource<Result<Option<crate::types::CurrentUser>, ServerFnError>>>()
            .expect("CurrentUser resource must be provided");
    let is_admin_user = move || {
        current_user
            .get()
            .and_then(Result::ok)
            .flatten()
            .is_some_and(|u| u.role == crate::types::UserRole::Admin)
    };

    view! {
        <Show when=show_nav>
            <div class="header-nav">
                <Suspense fallback=|| ()>
                    {move || (!is_admin_page() && is_admin_user()).then(|| view! {
                        <a
                            href="/admin"
                            class="header-nav-link"
                            data-testid="nav-admin-link"
                        >
                            {td!(Locale::uk, admin_nav_dashboard)}
                        </a>
                    })}
                </Suspense>
                <leptos::form::ActionForm action=logout_action>
                    <button
                        type="submit"
                        class="btn"
                        data-variant="secondary"
                        data-size="sm"
                        data-testid="logout-button"
                        disabled=move || !hydrated.get()
                    >
                        {td!(Locale::uk, nav_logout)}
                    </button>
                </leptos::form::ActionForm>
            </div>
        </Show>
    }
}

// ── Navigation helper ─────────────────────────────────────────────────────────

/// Redirect that works during both SSR and client-side hydration.
///
/// On the server: sets a 302 Location header via `leptos_axum::redirect`.
/// On the client: uses the router's `use_navigate` for SPA navigation.
fn isomorphic_redirect(path: &str) {
    #[cfg(feature = "ssr")]
    leptos_axum::redirect(path);

    #[cfg(not(feature = "ssr"))]
    {
        let navigate = leptos_router::hooks::use_navigate();
        navigate(path, leptos_router::NavigateOptions::default());
    }
}

// ── Auth guards ───────────────────────────────────────────────────────────────

/// Guard that requires authentication. Redirects to `/login` if unauthenticated.
/// If `require_onboarded=true`, also redirects to `/onboarding` if not yet onboarded.
/// If `require_onboarded=false` (onboarding page itself), redirects to `/` when already onboarded.
#[component]
fn AuthGuard(require_onboarded: bool, children: ChildrenFn) -> impl IntoView {
    let current_user =
        use_context::<Resource<Result<Option<crate::types::CurrentUser>, ServerFnError>>>()
            .expect("CurrentUser resource must be provided");

    view! {
        <Suspense fallback=|| ()>
            {move || {
                let children = children.clone();
                current_user
                    .get()
                    .map(|result| {
                        match result {
                            Ok(None) | Err(_) => {
                                isomorphic_redirect("/login");
                                ().into_any()
                            }
                            Ok(Some(ref user)) if require_onboarded && !user.onboarded => {
                                isomorphic_redirect("/onboarding");
                                ().into_any()
                            }
                            Ok(Some(ref user)) if !require_onboarded && user.onboarded => {
                                isomorphic_redirect("/");
                                ().into_any()
                            }
                            Ok(Some(_)) => children().into_any(),
                        }
                    })
            }}
        </Suspense>
    }
}

/// Guard that requires admin role. Redirects to `/` if not admin (or not logged in → `/login`).
#[component]
fn AdminGuard(children: ChildrenFn) -> impl IntoView {
    use crate::types::UserRole;

    let current_user =
        use_context::<Resource<Result<Option<crate::types::CurrentUser>, ServerFnError>>>()
            .expect("CurrentUser resource must be provided");

    view! {
        <div data-layout="admin">
            <Suspense fallback=|| ()>
                {move || {
                    let children = children.clone();
                    current_user
                        .get()
                        .map(|result| {
                            match result {
                                Ok(None) | Err(_) => {
                                    isomorphic_redirect("/login");
                                    ().into_any()
                                }
                                Ok(Some(ref user)) if user.role == UserRole::Admin => {
                                    children().into_any()
                                }
                                Ok(Some(_)) => {
                                    isomorphic_redirect("/");
                                    ().into_any()
                                }
                            }
                        })
                }}
            </Suspense>
        </div>
    }
}
