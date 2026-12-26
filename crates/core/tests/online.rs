//! Runs against a small server on this computer that answers like Lichess and Chess.com.
//! No test connects to the real sites.

mod common;

use std::collections::HashMap;
use std::convert::Infallible;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::body::Body;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use futures_util::StreamExt;
use futures_util::stream;
use movelight_core::Error;
use movelight_core::bot::{Bot, BotEvent, BotGame, BotRules};
use movelight_core::coach::LEVELS;
use movelight_core::import::{Addresses, GameResult, Order, Site, client, import};
use movelight_core::position::Side;
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio::sync::{mpsc, watch};
use tokio::time::timeout;

async fn serve(router: Router) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    address
}

// Import

fn order(site: Site, limit: usize, after: Option<i64>) -> Order {
    Order { site, player: "Learner".into(), limit, after }
}

async fn fetch(address: &str, order: &Order) -> Result<Vec<(String, GameResult)>, Error> {
    let addresses = Addresses { lichess: address.into(), chesscom: address.into() };
    let mut games = Vec::new();
    import(&client(), &addresses, order, |game| {
        games.push((game.site_id, game.result));
        Ok(())
    })
    .await?;
    Ok(games)
}

fn lichess_game(id: &str, winner: &str) -> String {
    json!({
        "id": id, "variant": "standard", "speed": "blitz", "status": "mate",
        "lastMoveAt": 1_795_636_732_233_i64, "winner": winner, "moves": "e4 e5 Nf3",
        "players": {
            "white": {"user": {"name": "Learner", "id": "learner"}, "rating": 1500},
            "black": {"user": {"name": "Rival", "id": "rival"}, "rating": 1480},
        },
    })
    .to_string()
}

#[tokio::test]
async fn lichess_games_arrive_piece_by_piece() {
    let queries = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&queries);
    let router = Router::new().route(
        "/api/games/user/{name}",
        get(
            async move |Query(query): Query<HashMap<String, String>>,
                        headers: HeaderMap| {
                assert_eq!(headers["accept"], "application/x-ndjson");
                assert!(!headers["user-agent"].is_empty());
                seen.lock().unwrap().push(query);
                let text = format!(
                    "{}\n{}\n",
                    lichess_game("one", "white"),
                    lichess_game("two", "black")
                );
                // Cuts lines and even words apart, as a real connection does.
                let parts: Vec<_> = text
                    .into_bytes()
                    .chunks(37)
                    .map(|part| Ok::<_, Infallible>(part.to_vec()))
                    .collect();
                Body::from_stream(stream::iter(parts))
            },
        ),
    );
    let address = serve(router).await;

    let games = fetch(&address, &order(Site::Lichess, 20, Some(1_000))).await.unwrap();
    assert_eq!(games, [("one".into(), GameResult::Win), ("two".into(), GameResult::Loss)]);
    let query = &queries.lock().unwrap()[0];
    assert_eq!(query["max"], "20");
    assert_eq!(query["since"], "1001000");
    // Games in progress must never be requested.
    assert_eq!((query["ongoing"].as_str(), query["finished"].as_str()), ("false", "true"));
}

fn chesscom(requests: Arc<Mutex<Vec<String>>>) -> Router {
    let months = async move |Path((_, year, month)): Path<(String, String, String)>| {
        requests.lock().unwrap().push(format!("{year}/{month}"));
        let game = |day: i64, white: &str, black: &str| {
            json!({
                "url": "https://www.chess.com/game/live/1", "uuid": format!("{month}-{day}"),
                "pgn": "[Event \"Live Chess\"]\n\n1. d4 d5 1-0\n",
                "end_time": month.parse::<i64>().unwrap() * 100 + day,
                "time_class": "rapid", "rules": "chess",
                "white": {"username": "Learner", "rating": 900, "result": white},
                "black": {"username": "Rival", "rating": 950, "result": black},
            })
        };
        Json(json!({"games": [game(1, "win", "resigned"), game(2, "timeout", "win")]}))
    };
    Router::new()
        .route(
            "/pub/player/{name}/games/archives",
            get(async |Path(name): Path<String>| {
                assert_eq!(name, "learner", "the site expects lower case");
                let month =
                    |month| format!("https://elsewhere.example/x/games/2026/{month}");
                Json(json!({"archives": [month("10"), month("11"), month("12")]}))
            }),
        )
        .route("/pub/player/{name}/games/{year}/{month}", get(months))
}

#[tokio::test]
async fn chess_com_months_are_read_from_the_newest_until_there_are_enough_games() {
    let requests = Arc::new(Mutex::new(Vec::new()));
    let address = serve(chesscom(Arc::clone(&requests))).await;

    let games = fetch(&address, &order(Site::Chesscom, 3, None)).await.unwrap();
    let ids: Vec<_> = games.iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(ids, ["12-2", "12-1", "11-2"]);
    assert_eq!(games[0].1, GameResult::Loss);
    assert_eq!(*requests.lock().unwrap(), ["2026/12", "2026/11"]);

    // Everything up to the first game of November is already there.
    let games = fetch(&address, &order(Site::Chesscom, 100, Some(1101))).await.unwrap();
    assert_eq!(games.len(), 3);
}

#[tokio::test]
async fn problems_are_explained() {
    for (status, expected) in [
        (StatusCode::NOT_FOUND, "has no player called Learner"),
        (StatusCode::TOO_MANY_REQUESTS, "asks for a pause"),
        (StatusCode::BAD_GATEWAY, "answered with an error"),
    ] {
        let address = serve(Router::new().fallback(async move || status)).await;
        for site in [Site::Lichess, Site::Chesscom] {
            let error = fetch(&address, &order(site, 1, None)).await.unwrap_err();
            assert!(error.to_string().contains(expected), "{error}");
        }
    }
    let error =
        fetch("http://127.0.0.1:9", &order(Site::Lichess, 1, None)).await.unwrap_err();
    assert_eq!(error.to_string(), "Could not connect. Check your internet connection.");
}

// Bot

/// Plays the part of Lichess in one game.
struct Lichess {
    calls: Mutex<Vec<String>>,
    /// Lines for the event stream and for the game stream.
    events: mpsc::UnboundedSender<String>,
    event_lines: Mutex<Option<mpsc::UnboundedReceiver<String>>>,
    game_streams: Mutex<Vec<Vec<Value>>>,
    updates: Mutex<Option<mpsc::UnboundedSender<String>>>,
    after_move: Value,
}

impl Lichess {
    /// `game_streams` holds what each connection to the game starts with, last one
    /// first. All but the final connection break off afterwards.
    fn new(game_streams: Vec<Vec<Value>>, after_move: Value) -> Arc<Self> {
        let (events, event_lines) = mpsc::unbounded_channel();
        Arc::new(Self {
            calls: Mutex::default(),
            events,
            event_lines: Mutex::new(Some(event_lines)),
            game_streams: Mutex::new(game_streams),
            updates: Mutex::default(),
            after_move,
        })
    }

    fn send(&self, event: &Value) {
        self.events.send(format!("{event}\n")).unwrap();
    }

    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
}

type Shared = State<Arc<Lichess>>;

fn body(first: Vec<String>, rest: Option<mpsc::UnboundedReceiver<String>>) -> Response {
    let first = stream::iter(first);
    let line = |line: String| Ok::<_, Infallible>(line);
    match rest {
        None => Body::from_stream(first.map(line)),
        Some(rest) => {
            let rest =
                stream::unfold(rest, async |mut rest| Some((rest.recv().await?, rest)));
            Body::from_stream(first.chain(rest).map(line))
        }
    }
    .into_response()
}

fn lichess(state: Arc<Lichess>) -> Router {
    Router::new()
        .route(
            "/api/account",
            get(async |headers: HeaderMap| {
                match headers["authorization"].to_str().unwrap() {
                    "Bearer bot" => {
                        Json(json!({"id": "bot0", "username": "Bot0", "title": "BOT"}))
                            .into_response()
                    }
                    "Bearer person" => {
                        Json(json!({"id": "me", "username": "Me", "title": "GM"}))
                            .into_response()
                    }
                    _ => StatusCode::UNAUTHORIZED.into_response(),
                }
            }),
        )
        .route(
            "/api/stream/event",
            get(async |State(state): Shared| {
                let lines = state.event_lines.lock().unwrap().take();
                body(vec!["\n".into()], lines)
            }),
        )
        .route(
            "/api/challenge/{id}/{answer}",
            post(
                async |State(state): Shared,
                       Path((id, answer)): Path<(String, String)>,
                       form: String| {
                    state
                        .calls
                        .lock()
                        .unwrap()
                        .push(format!("{answer} {id} {form}").trim().into());
                    if answer == "accept" {
                        state.send(&json!({"type": "gameStart", "game": {"gameId": id}}));
                    }
                    Json(json!({"ok": true}))
                },
            ),
        )
        .route(
            "/api/bot/game/stream/{id}",
            get(async |State(state): Shared| {
                let mut streams = state.game_streams.lock().unwrap();
                let first = streams.pop().unwrap();
                let first = first.iter().map(|line| format!("{line}\n")).collect();
                if !streams.is_empty() {
                    return body(first, None);
                }
                let (sender, receiver) = mpsc::unbounded_channel();
                *state.updates.lock().unwrap() = Some(sender);
                body(first, Some(receiver))
            }),
        )
        .route(
            "/api/bot/game/{id}/move/{uci}",
            post(async |State(state): Shared, Path((_, uci)): Path<(String, String)>| {
                state.calls.lock().unwrap().push(format!("move {uci}"));
                let updates = state.updates.lock().unwrap();
                updates.as_ref().unwrap().send(format!("{}\n", state.after_move)).unwrap();
                Json(json!({"ok": true}))
            }),
        )
        .with_state(state)
}

fn challenge(id: &str, rated: bool) -> Value {
    json!({"type": "challenge", "challenge": {
        "id": id, "rated": rated, "speed": "blitz",
        "challenger": {"id": "rival", "name": "Rival", "rating": 1500},
        "destUser": {"id": "bot0", "name": "Bot0", "title": "BOT"},
        "variant": {"key": "standard", "name": "Standard"},
        "timeControl": {"type": "clock", "limit": 180, "increment": 2, "show": "3+2"},
    }})
}

fn state(moves: &str, status: &str, winner: Option<&str>) -> Value {
    let mut state = json!({
        "type": "gameState", "moves": moves, "status": status,
        "wtime": 20_000, "btime": 20_000, "winc": 0, "binc": 0,
    });
    if let Some(winner) = winner {
        state["winner"] = winner.into();
    }
    state
}

fn game(fen: &str, state: &Value) -> Value {
    json!({
        "type": "gameFull", "id": "game1", "initialFen": fen, "state": state,
        "white": {"id": "rival", "name": "Rival", "title": null, "rating": 1500},
        "black": {"id": "bot0", "name": "Bot0", "title": "BOT", "rating": 2000},
    })
}

/// Runs the bot until the game is over and then asks it to stop.
async fn play(site: &Arc<Lichess>) -> (Vec<BotEvent>, BotGame) {
    let address = serve(lichess(Arc::clone(site))).await;
    let bot = Bot::sign_in(client(), &address, "bot").await.unwrap();
    assert_eq!(bot.name, "Bot0");
    let (stop, stopping) = watch::channel(false);
    let events = Mutex::new(Vec::new());
    let result = Mutex::new(None);
    let rules = BotRules { level: 12, rated: false, people: true };
    let engine = common::engine();
    let report = |event: BotEvent| {
        if let BotEvent::Game(game) = &event
            && game.ended.is_some()
        {
            *result.lock().unwrap() = Some(game.clone());
            stop.send_replace(true);
        }
        events.lock().unwrap().push(event);
    };
    let run = bot.run(&engine, &LEVELS[11], rules, stopping, &report);
    timeout(Duration::from_secs(40), run).await.expect("the game should be over by now");
    let game = result.lock().unwrap().take().unwrap();
    (events.into_inner().unwrap(), game)
}

#[tokio::test]
async fn accounts_of_people_are_refused() {
    let address = serve(lichess(Lichess::new(vec![], Value::Null))).await;
    let error = Bot::sign_in(client(), &address, "person").await.err().unwrap();
    assert!(error.to_string().starts_with("Me is not a bot account."), "{error}");
    let error = Bot::sign_in(client(), &address, "wrong").await.err().unwrap();
    assert!(error.to_string().contains("does not accept this token"), "{error}");
}

#[tokio::test]
#[ignore = "needs Stockfish"]
async fn the_bot_answers_challenges_and_gives_mate() {
    let before_mate = "rnbqkbnr/pppp1ppp/8/4p3/6P1/5P2/PPPPP2P/RNBQKBNR b KQkq - 0 2";
    let site = Lichess::new(
        vec![vec![game(before_mate, &state("", "started", None))]],
        state("d8h4", "mate", Some("black")),
    );
    site.send(&challenge("rated1", true));
    site.send(&challenge("game1", false));
    let (events, game) = play(&site).await;

    assert_eq!(site.calls(), ["decline rated1 reason=casual", "accept game1", "move d8h4"]);
    assert_eq!((game.side, game.winner), (Side::Black, Some(Side::Black)));
    assert_eq!(game.ended.as_deref(), Some("mate"));
    assert_eq!(game.moves, ["d8h4"]);
    assert_eq!(events[0], BotEvent::Waiting);
    assert_eq!(events[1], BotEvent::Challenge { from: "Rival".into(), accepted: false });
    assert_eq!(events.last(), Some(&BotEvent::Stopped { message: None }));
}

#[tokio::test]
#[ignore = "needs Stockfish"]
async fn the_bot_survives_a_lost_connection_and_understands_castling() {
    // Lichess writes castling as king to rook.
    let moves = "e2e4 e7e5 g1f3 b8c6 f1c4 g8f6 e1h1";
    let running = game("startpos", &state(moves, "started", None));
    let too_early = json!({"type": "chatLine", "username": "Rival", "text": "hello"});
    let site = Lichess::new(
        vec![vec![too_early.clone(), running], vec![too_early]],
        state(moves, "resign", Some("black")),
    );
    site.send(&challenge("game1", false));
    let (_, game) = play(&site).await;

    assert_eq!(game.moves.last().unwrap(), "e1g1");
    assert_eq!(game.ended.as_deref(), Some("resign"));
    assert!(game.score.is_some());
    assert_eq!(site.calls().len(), 2, "{:?}", site.calls());
}
