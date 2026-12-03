use shared::events::{EventCategory, EventLogEntry, EventLogQuery, EventType};
use shared::{query_param, AuthSession};
use uuid::Uuid;
use wasm_bindgen::JsValue;
use web_sys::HtmlInputElement;
use yew::prelude::*;
use yew_router::hooks::use_navigator;

use crate::api;
use crate::route::Route;

#[derive(Properties, PartialEq)]
pub struct EventLogViewProps {
    pub auth: Option<AuthSession>,
}

/// The category in the page URL (`/admin/log?category=sign_in`), so the
/// Admin menu can link straight to the sign-in log.
fn category_from_url() -> Option<EventCategory> {
    web_sys::window()
        .and_then(|w| w.location().search().ok())
        .and_then(|search| query_param(&search, "category"))
        .and_then(|c| EventCategory::parse(&c))
}

/// `created_at` (RFC 3339) in the browser's locale and time zone.
fn local_time(created_at: &str) -> String {
    let date = js_sys::Date::new(&JsValue::from_str(created_at));
    if date.get_time().is_nan() {
        return created_at.to_owned();
    }
    String::from(date.to_locale_string("default", &JsValue::UNDEFINED))
}

/// Admin-only: the app-wide event log — sign-ins (and failed attempts),
/// account changes, places added / edited / deleted, ratings, saves,
/// invites and admin actions. Filter by category chip or free text; tap a
/// row for its exact time, IP and device.
#[function_component(EventLogView)]
pub fn event_log_view(props: &EventLogViewProps) -> Html {
    let category = use_state(category_from_url);
    let search_input = use_state(String::new);
    let applied_q = use_state(String::new);
    let entries = use_state(Vec::<EventLogEntry>::new);
    let next_before = use_state(|| None::<i64>);
    let loading = use_state(|| true);
    let error = use_state(String::new);
    let expanded = use_state(|| None::<i64>);
    let navigator = use_navigator().expect("BrowserRouter provides a navigator");
    let is_admin = props.auth.as_ref().is_some_and(|s| s.is_admin);

    // (Re)load the first page whenever a filter changes.
    {
        let entries = entries.clone();
        let next_before = next_before.clone();
        let loading = loading.clone();
        let error = error.clone();
        let expanded = expanded.clone();
        use_effect_with(
            ((*category), (*applied_q).clone(), is_admin),
            move |(category, q, is_admin)| {
                if *is_admin {
                    let query = EventLogQuery {
                        category: category.map(|c| c.as_str().to_owned()),
                        q: Some(q.clone()),
                        ..Default::default()
                    };
                    loading.set(true);
                    error.set(String::new());
                    expanded.set(None);
                    wasm_bindgen_futures::spawn_local(async move {
                        match api::fetch_event_log(&query).await {
                            Ok(page) => {
                                entries.set(page.events);
                                next_before.set(page.next_before);
                            }
                            Err(msg) => {
                                entries.set(Vec::new());
                                next_before.set(None);
                                error.set(msg);
                            }
                        }
                        loading.set(false);
                    });
                }
                || ()
            },
        );
    }

    let go_back = {
        let navigator = navigator.clone();
        Callback::from(move |_| navigator.push(&Route::Admin))
    };

    if !is_admin {
        let go_to_account = Callback::from(move |_| navigator.push(&Route::Account));
        return html! {
            <div class="screen sb-scroll">
                <div class="screen-title">{"Activity log"}</div>
                <div class="screen-sub mb-md">{"This page is for admin accounts only."}</div>
                <button class="alt-auth-btn" onclick={go_to_account}>
                    <span class="mi">{"login"}</span>{"Go to Account"}
                </button>
            </div>
        };
    }

    let load_more = {
        let category = category.clone();
        let applied_q = applied_q.clone();
        let entries = entries.clone();
        let next_before = next_before.clone();
        let loading = loading.clone();
        let error = error.clone();
        Callback::from(move |_| {
            let Some(before) = *next_before else { return };
            if *loading {
                return;
            }
            let query = EventLogQuery {
                category: category.map(|c| c.as_str().to_owned()),
                q: Some((*applied_q).clone()),
                before: Some(before),
                ..Default::default()
            };
            loading.set(true);
            let entries = entries.clone();
            let next_before = next_before.clone();
            let loading = loading.clone();
            let error = error.clone();
            wasm_bindgen_futures::spawn_local(async move {
                match api::fetch_event_log(&query).await {
                    Ok(page) => {
                        let mut all = (*entries).clone();
                        all.extend(page.events);
                        entries.set(all);
                        next_before.set(page.next_before);
                    }
                    Err(msg) => error.set(msg),
                }
                loading.set(false);
            });
        })
    };

    let on_search_input = {
        let search_input = search_input.clone();
        Callback::from(move |e: InputEvent| {
            if let Some(el) = e.target_dyn_into::<HtmlInputElement>() {
                search_input.set(el.value());
            }
        })
    };
    let on_search_submit = {
        let search_input = search_input.clone();
        let applied_q = applied_q.clone();
        Callback::from(move |e: SubmitEvent| {
            e.prevent_default();
            applied_q.set(search_input.trim().to_owned());
        })
    };
    let clear_search = {
        let search_input = search_input.clone();
        let applied_q = applied_q.clone();
        Callback::from(move |_| {
            search_input.set(String::new());
            applied_q.set(String::new());
        })
    };

    let chip = |c: Option<EventCategory>| {
        let on = *category == c;
        let (icon, label) = match c {
            Some(c) => (c.icon(), c.label()),
            None => ("list", "All"),
        };
        let onclick = {
            let category = category.clone();
            Callback::from(move |_| category.set(c))
        };
        html! {
            <button class={classes!("chip", on.then_some("on"))} {onclick}>
                <span class="mi">{icon}</span>{label}
            </button>
        }
    };

    let row = |e: &EventLogEntry| {
        let event_type = EventType::parse(&e.event_type);
        let icon = event_type.map_or("history", EventType::icon);
        let failed = event_type.is_some_and(EventType::is_failure);
        let open = *expanded == Some(e.id);
        let toggle = {
            let expanded = expanded.clone();
            let id = e.id;
            Callback::from(move |_| expanded.set(if open { None } else { Some(id) }))
        };
        let actor = if e.actor_name.is_empty() {
            "unknown user"
        } else {
            &e.actor_name
        };
        let place_link = (e.subject_type == "place")
            .then(|| Uuid::parse_str(&e.subject_id).ok())
            .flatten()
            .filter(|_| e.event_type != "place_deleted")
            .map(|id| {
                let navigator = navigator.clone();
                Callback::from(move |ev: MouseEvent| {
                    ev.stop_propagation();
                    navigator.push(&Route::Place { id });
                })
            });
        html! {
            <div
                class={classes!("review-card", "log-row", failed.then_some("log-fail"))}
                key={e.id}
                onclick={toggle}
            >
                <div class="review-name log-summary">
                    <span class="mi">{icon}</span>
                    <span>{&e.summary}</span>
                </div>
                <div class="review-time">{format!("{actor} · {}", e.time_ago)}</div>
                if open {
                    <div class="log-meta">
                        <div>{local_time(&e.created_at)}</div>
                        if !e.ip.is_empty() {
                            <div>{format!("IP {}", e.ip)}</div>
                        }
                        if !e.user_agent.is_empty() {
                            <div class="log-ua">{&e.user_agent}</div>
                        }
                        if e.ip.is_empty() && e.user_agent.is_empty() {
                            <div>{"No IP or device recorded (from history before this log existed)."}</div>
                        }
                        if let Some(onclick) = place_link {
                            <button class="alt-auth-btn mt-sm" {onclick}>
                                <span class="mi">{"open_in_new"}</span>{"Open place"}
                            </button>
                        }
                    </div>
                }
            </div>
        }
    };

    let searching = !applied_q.is_empty();
    html! {
        <div class="screen sb-scroll">
            <div class="screen-title">{"Activity log"}</div>
            <button class="alt-auth-btn mb-md" onclick={go_back}>
                <span class="mi">{"arrow_back"}</span>{"Back"}
            </button>
            <div class="screen-sub mb-md">
                {"Everything people do in the app, newest first. Tap an entry for its exact time, IP and device."}
            </div>

            <form class="searchbar" onsubmit={on_search_submit}>
                <button class="search-submit" type="submit" aria-label="Search">
                    <span class="mi">{"search"}</span>
                </button>
                <input
                    class="search-input"
                    placeholder="Search people, places, IPs…"
                    value={(*search_input).clone()}
                    oninput={on_search_input}
                />
                if searching || !search_input.is_empty() {
                    <button class="search-clear" type="button" onclick={clear_search}>
                        <span class="mi">{"close"}</span>
                    </button>
                }
            </form>
            <div class="chips log-chips">
                { chip(None) }
                { for EventCategory::ALL.into_iter().map(|c| chip(Some(c))) }
            </div>

            if !error.is_empty() {
                <div class="auth-note mt-md" style="color:var(--danger)">{(*error).clone()}</div>
            }

            if *loading && entries.is_empty() {
                <div class="auth-note mt-md">{"Loading…"}</div>
            } else if entries.is_empty() && error.is_empty() {
                <div class="empty">
                    <span class="mi">{"history"}</span>
                    <div class="empty-title">{"No events"}</div>
                    <div class="empty-sub">
                        {if searching { "Nothing matches that search." } else { "Nothing has been logged in this category yet." }}
                    </div>
                </div>
            } else {
                <div class="cards mt-md pb-24">
                    { for entries.iter().map(row) }
                    if next_before.is_some() {
                        <button class="alt-auth-btn" onclick={load_more} disabled={*loading}>
                            <span class="mi">{"expand_more"}</span>
                            {if *loading { "Loading…" } else { "Load older events" }}
                        </button>
                    }
                </div>
            }
        </div>
    }
}
