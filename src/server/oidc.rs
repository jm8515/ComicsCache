//! OAuth2 / OpenID Connect single sign-on (authorization-code flow).
//! The identity is read from the provider's userinfo endpoint over TLS, then a normal session starts.

use super::{Handled, Reply, Req};
use rand::distr::Alphanumeric;
use rand::RngExt;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

fn pending() -> &'static Mutex<HashMap<String, Instant>> {
    static P: OnceLock<Mutex<HashMap<String, Instant>>> = OnceLock::new();
    P.get_or_init(|| Mutex::new(HashMap::new()))
}

fn discovery(issuer: &str) -> Result<Value, String> {
    let url = format!(
        "{}/.well-known/openid-configuration",
        issuer.trim_end_matches('/')
    );
    let body = crate::http::get_text(&url, Duration::from_millis(100))?;
    serde_json::from_str(&body)
        .map_err(|e| format!("The identity provider's configuration is unreadable: {e}"))
}

fn redirect_uri(req: &Req) -> String {
    format!("{}/auth/oidc/callback", req.base_url)
}

pub fn handle(req: &Req, rest: &[&str]) -> Handled {
    let st = req.core.settings();
    if !st.oidc_enabled {
        return Err(Reply::error(404, "Single sign-on isn't enabled"));
    }
    match rest {
        ["login"] => {
            let conf = discovery(&st.oidc_issuer).map_err(|e| Reply::error(502, &e))?;
            let auth_ep = conf["authorization_endpoint"]
                .as_str()
                .ok_or_else(|| Reply::error(502, "The provider has no authorization endpoint"))?;
            let state: String = rand::rng()
                .sample_iter(&Alphanumeric)
                .take(32)
                .map(char::from)
                .collect();
            {
                let mut p = pending().lock().unwrap();
                p.retain(|_, t| t.elapsed() < Duration::from_secs(600));
                p.insert(state.clone(), Instant::now());
            }
            let url = format!(
                "{auth_ep}?response_type=code&client_id={}&redirect_uri={}&scope={}&state={state}",
                urlencoding::encode(&st.oidc_client_id),
                urlencoding::encode(&redirect_uri(req)),
                urlencoding::encode("openid profile email")
            );
            Ok(Reply::redirect(&url))
        }
        ["callback"] => {
            let state = req.q("state").unwrap_or("");
            if pending().lock().unwrap().remove(state).is_none() {
                return Err(Reply::error(
                    400,
                    "This sign-in link expired; please try again",
                ));
            }
            let code = req
                .q("code")
                .ok_or_else(|| Reply::error(400, "The provider didn't send a sign-in code"))?;
            let conf = discovery(&st.oidc_issuer).map_err(|e| Reply::error(502, &e))?;
            let token_ep = conf["token_endpoint"]
                .as_str()
                .ok_or_else(|| Reply::error(502, "No token endpoint"))?;
            let tokens: Value = crate::http::agent()
                .post(token_ep)
                .send_form(&[
                    ("grant_type", "authorization_code"),
                    ("code", code),
                    ("redirect_uri", &redirect_uri(req)),
                    ("client_id", &st.oidc_client_id),
                    ("client_secret", &st.oidc_client_secret),
                ])
                .map_err(|e| {
                    Reply::error(
                        502,
                        &format!(
                            "The provider refused the sign-in: {}",
                            crate::logging::redact(&e.to_string())
                        ),
                    )
                })?
                .into_json()
                .map_err(|e| Reply::error(502, &e.to_string()))?;
            let access = tokens["access_token"]
                .as_str()
                .ok_or_else(|| Reply::error(502, "No access token returned"))?;
            let ui_ep = conf["userinfo_endpoint"]
                .as_str()
                .ok_or_else(|| Reply::error(502, "No userinfo endpoint"))?;
            let info: Value = crate::http::agent()
                .get(ui_ep)
                .set("Authorization", &format!("Bearer {access}"))
                .call()
                .map_err(|e| Reply::error(502, &crate::logging::redact(&e.to_string())))?
                .into_json()
                .map_err(|e| Reply::error(502, &e.to_string()))?;
            let sub = info["sub"]
                .as_str()
                .ok_or_else(|| Reply::error(502, "The provider didn't identify the user"))?;
            let user = crate::auth::user_for_oidc(
                &req.core.db,
                sub,
                info["preferred_username"].as_str().unwrap_or(""),
                info["email"].as_str().unwrap_or(""),
                st.oidc_auto_create_users,
            )
            .ok_or_else(|| {
                Reply::error(
                    403,
                    "Your account isn't allowed here; ask an admin to create it",
                )
            })?;
            let token = crate::auth::create_session(
                &req.core.db,
                user.id,
                true,
                st.session_days,
                st.remember_me_days,
            );
            Ok(Reply::redirect("/").with_header(
                "Set-Cookie",
                &format!(
                    "cc_session={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age={}",
                    st.remember_me_days as u64 * 86400
                ),
            ))
        }
        _ => Err(Reply::not_found()),
    }
}
