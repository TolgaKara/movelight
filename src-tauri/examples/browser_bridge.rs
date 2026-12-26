//! Serves the interface and the commands of Movelight to an ordinary browser, so that the
//! tests in `e2e` can use the real engine and the real data without opening a window.
//! It keeps the progress in memory and never touches the password store.
//!
//!     vite build --mode bridge && cargo run -p movelight --example browser_bridge
//!
//! `MOVELIGHT_SITES` replaces the addresses of Lichess and Chess.com, and
//! `MOVELIGHT_DATA` the folder with the training data.

use std::convert::Infallible;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use axum::Router;
use axum::body::Bytes;
use axum::extract::{Path as UrlPath, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use futures_util::{Stream, StreamExt, stream};
use movelight::{App, Memory, Places, with_commands};
use movelight_core::import::Addresses;
use movelight_core::store::Store;
use tauri::ipc::{CallbackFn, InvokeBody, InvokeResponseBody};
use tauri::test::{
    INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder, mock_context, noop_assets,
};
use tauri::webview::InvokeRequest;
use tauri::{Listener, Manager, WebviewWindow, WebviewWindowBuilder};
use tokio::net::TcpListener;
use tokio::sync::broadcast;

const EVENTS: [&str; 4] = ["advice", "bot", "import", "review"];

struct Bridge {
    window: WebviewWindow<MockRuntime>,
    events: broadcast::Sender<String>,
    interface: PathBuf,
    policy: HeaderValue,
}

fn main() {
    let app = with_commands(mock_builder())
        .build(mock_context(noop_assets()))
        .expect("the application should start");
    let mut places = Places::in_repository();
    if let Some(data) = std::env::var_os("MOVELIGHT_DATA") {
        places.data = data.into();
    }
    let addresses = match std::env::var("MOVELIGHT_SITES") {
        Ok(address) => Addresses { lichess: address.clone(), chesscom: address },
        Err(_) => Addresses::default(),
    };
    let store = Store::in_memory().expect("the progress should fit into memory");
    app.manage(App::new(app.handle(), &places, store, addresses, Memory::default()));

    let events = broadcast::Sender::new(1024);
    for name in EVENTS {
        let sender = events.clone();
        app.listen_any(name, move |event| {
            // Nobody is listening while the page loads.
            let _ = sender
                .send(format!(r#"{{"event":"{name}","payload":{}}}"#, event.payload()));
        });
    }
    let window = WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default())
        .build()
        .expect("the window should exist");
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let bridge = Arc::new(Bridge {
        window,
        events,
        interface: here.join("../dist-bridge"),
        policy: policy(&here.join("tauri.conf.json")),
    });
    tauri::async_runtime::block_on(serve(bridge));
}

/// The content security policy of the application, except that commands travel over HTTP.
fn policy(config: &Path) -> HeaderValue {
    let text =
        std::fs::read_to_string(config).expect("the configuration should be readable");
    let config: serde_json::Value = serde_json::from_str(&text).expect("it should be JSON");
    let policy =
        config["app"]["security"]["csp"].as_str().expect("it should have a policy");
    let policy = policy.replace("ipc: http://ipc.localhost", "'self'");
    HeaderValue::from_str(&policy).expect("the policy should fit into a header")
}

async fn serve(bridge: Arc<Bridge>) {
    let router = Router::new()
        .route("/invoke/{command}", post(invoke))
        .route("/events", get(events))
        .fallback(file)
        .with_state(bridge);
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port should be free");
    let address = listener.local_addr().expect("the listener should have an address");
    println!("http://{address}");
    axum::serve(listener, router).await.expect("the server should keep running");
}

async fn invoke(
    State(bridge): State<Arc<Bridge>>,
    UrlPath(command): UrlPath<String>,
    body: Bytes,
) -> Response {
    let Ok(arguments) = serde_json::from_slice(&body) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let answer = tokio::task::spawn_blocking(move || {
        let request = InvokeRequest {
            cmd: command,
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: "tauri://localhost".parse().expect("the address is valid"),
            body: InvokeBody::Json(arguments),
            headers: header::HeaderMap::default(),
            invoke_key: INVOKE_KEY.to_owned(),
        };
        get_ipc_response(&bridge.window, request)
    });
    let (status, text) = match answer.await.expect("commands should not panic") {
        Ok(InvokeResponseBody::Json(json)) => (StatusCode::OK, json),
        Ok(InvokeResponseBody::Raw(_)) => {
            return StatusCode::NOT_IMPLEMENTED.into_response();
        }
        Err(error) => (StatusCode::UNPROCESSABLE_ENTITY, error.to_string()),
    };
    (status, [(header::CONTENT_TYPE, "application/json")], text).into_response()
}

async fn events(
    State(bridge): State<Arc<Bridge>>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let lines = stream::unfold(bridge.events.subscribe(), async |mut events| {
        Some((events.recv().await.ok()?, events))
    });
    // Tells the page that from now on it will not miss anything.
    let ready = stream::iter([Ok(Event::default().event("ready").data("{}"))]);
    let lines = lines.map(|line| Ok(Event::default().data(line)));
    Sse::new(ready.chain(lines)).keep_alive(KeepAlive::default())
}

async fn file(State(bridge): State<Arc<Bridge>>, uri: axum::http::Uri) -> Response {
    let name = match uri.path().trim_start_matches('/') {
        "" => "index.html",
        name if name.contains("..") => return StatusCode::NOT_FOUND.into_response(),
        name => name,
    };
    let kind = match name.rsplit('.').next() {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript",
        Some("css") => "text/css",
        Some("svg") => "image/svg+xml",
        Some("woff2") => "font/woff2",
        _ => "application/octet-stream",
    };
    let Ok(content) = std::fs::read(bridge.interface.join(name)) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let headers = [
        (header::CONTENT_TYPE, HeaderValue::from_static(kind)),
        (header::CONTENT_SECURITY_POLICY, bridge.policy.clone()),
    ];
    (headers, content).into_response()
}
