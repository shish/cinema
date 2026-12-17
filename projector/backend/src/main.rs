use axum::body::Bytes;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Query, State};
use axum::http::{header::HOST, Request};
use axum::{
    body::Body,
    response::{Html, IntoResponse, Response},
    routing::get,
    Json, Router,
};
use clap::Parser;
use futures::stream::StreamExt;
use futures::SinkExt;
use maud::html;
use serde::Deserialize;
use std::collections::HashMap;
use std::convert::Infallible;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, SystemTime};
use tokio::net::TcpListener;
use tokio::sync::RwLock;
use tower_http::{services::ServeDir, trace::TraceLayer};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

mod errs;
mod room;

#[derive(Debug, Deserialize, Clone)]
pub struct LoginArgs {
    room: String,
    user: String,
    sess: String,
}

#[derive(Debug, Deserialize, Clone)]
struct MovieMetadata {
    title: String,
    thumbnail: String,
}

struct AppState {
    rooms: RwLock<HashMap<String, Arc<RwLock<room::Room>>>>,
    movie_dir: PathBuf,
    spa_index: PathBuf,
}

// A website for watching movies together (backend)
#[derive(Parser)]
#[clap(author, version, about, long_about = None)]
pub struct Args {
    /// Where the source videos are
    #[clap(short = 'm', long, default_value = "/media/processed")]
    pub movies: PathBuf,
    /// Where the single-page application files are
    #[clap(short = 's', long, default_value = "dist")]
    pub spa: PathBuf,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args = Args::parse();
    tracing_subscriber::registry()
        .with(tracing_subscriber::EnvFilter::new(
            std::env::var("RUST_LOG").unwrap_or_else(|_| "cinema=info".into()),
        ))
        .with(
            tracing_subscriber::fmt::layer(), //.with_span_events(FmtSpan::ENTER | FmtSpan::CLOSE)
        )
        .init();
    let rooms = HashMap::new();

    let app_state = Arc::new(AppState {
        rooms: RwLock::new(rooms),
        movie_dir: args.movies,
        spa_index: args.spa.join("index.html"),
    });
    let index_state = app_state.clone();
    let index_fallback = tower::service_fn(move |request: Request<Body>| {
        let state = index_state.clone();
        async move {
            let response = match serve_index(request, state).await {
                Ok(response) => response,
                Err(error) => error.into_response(),
            };
            Ok::<Response, Infallible>(response)
        }
    });
    let app = Router::new()
        .route("/api/time", get(handle_time))
        .route("/api/room", get(handle_room))
        .nest_service("/files/", ServeDir::new(&app_state.movie_dir))
        .fallback_service(ServeDir::new(args.spa).fallback(index_fallback))
        .layer(TraceLayer::new_for_http())
        .with_state(app_state);

    let addr = SocketAddr::from(([0, 0, 0, 0], 2001));
    let listener = TcpListener::bind(addr).await?;
    tracing::info!("listening on {}", addr);
    axum::serve(listener, app).await?;

    Ok(())
}

async fn handle_time() -> axum::response::Result<impl IntoResponse, errs::CustomError> {
    let duration = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH)?;
    Ok(Json(duration.as_secs_f64()))
}

async fn serve_index(
    request: Request<Body>,
    state: Arc<AppState>,
) -> axum::response::Result<Response, errs::CustomError> {
    let uri = request.uri();
    let host = request
        .headers()
        .get(HOST)
        .ok_or_else(|| anyhow::anyhow!("request does not contain a Host header"))?
        .to_str()
        .map_err(anyhow::Error::from)?;
    let scheme = uri
        .scheme_str()
        .or_else(|| {
            request
                .headers()
                .get("x-forwarded-proto")
                .and_then(|value| value.to_str().ok())
        })
        .unwrap_or("https");
    let current_url = format!("{scheme}://{host}{}", uri.path());
    let index = tokio::fs::read_to_string(&state.spa_index)
        .await
        .map_err(anyhow::Error::from)?;
    let room = if let Some(room_code) = uri
        .path()
        .strip_prefix("/r/")
        .filter(|room_code| !room_code.is_empty() && !room_code.contains('/'))
    {
        let room_code = room_code.to_uppercase();
        state.rooms.read().await.get(&room_code).cloned()
    } else {
        None
    };
    let file_id = if let Some(room) = room {
        let room = room.read().await;
        match &room.video_state {
            room::VideoState::Video(file_id, _) => Some(file_id.clone()),
            room::VideoState::NoVideo(()) => None,
        }
    } else {
        None
    };

    let movie = if let Some(file_id) = file_id.as_deref() {
        let movies_path = state.movie_dir.join("movies.json");
        let movies = tokio::fs::read_to_string(movies_path)
            .await
            .map_err(anyhow::Error::from)?;
        let movies: HashMap<String, MovieMetadata> =
            serde_json::from_str(&movies).map_err(anyhow::Error::from)?;
        movies.get(file_id).cloned()
    } else {
        None
    };
    let (title, image_url) = match movie {
        Some(movie) => (
            format!("Cinema - {}", movie.title),
            format!("{scheme}://{host}/files/{}", &movie.thumbnail),
        ),
        None => ("Cinema".to_string(), format!("{scheme}://{host}/card.jpg")),
    };
    let metadata = html! {
        title { (title) }
        meta name="description" content="Self-hosted watch-party streaming app ❤️";
        meta property="og:type" content="website";
        meta property="og:site_name" content="Cinema";
        meta property="og:title" content=(title);
        meta property="og:description" content="📺🍿👀🍿👀🍿👀";
        meta property="og:url" content=(current_url);
        meta property="og:image" content=(image_url);
        meta name="twitter:card" content="summary";
        meta name="twitter:title" content=(title);
        meta name="twitter:description" content="📺🍿👀🍿👀🍿👀";
        meta name="twitter:image" content=(image_url);
    }
    .into_string();
    let head_end = index
        .find("</head>")
        .ok_or_else(|| anyhow::anyhow!("index.html does not contain </head>"))?;
    let index = format!("{}{}{}", &index[..head_end], metadata, &index[head_end..]);

    Ok(Html(index).into_response())
}

async fn handle_room(
    ws: WebSocketUpgrade,
    Query(mut login): Query<LoginArgs>,
    State(state): State<Arc<AppState>>,
) -> axum::response::Result<impl IntoResponse, errs::CustomError> {
    login.room = login.room.to_uppercase();
    Ok(ws.on_upgrade(|socket| room_websocket(socket, login, state)))
}

#[tracing::instrument(name="", skip_all, fields(room=?login.room, user=?login.user))]
async fn room_websocket(socket: WebSocket, login: LoginArgs, state: Arc<AppState>) {
    _room_websocket(socket, login, state)
        .await
        .unwrap_or_else(|e| tracing::error!("Error: {}", e));
}

async fn _room_websocket(
    socket: WebSocket,
    login: LoginArgs,
    state: Arc<AppState>,
) -> anyhow::Result<()> {
    // Find our room, creating it if it doesn't exist
    let locked_room = {
        let mut rooms_lookup = state.rooms.write().await;
        rooms_lookup
            .entry(login.room.clone())
            .or_insert_with(|| {
                Arc::new(RwLock::new(room::Room::new(
                    login.room.clone(),
                    login.user.clone(),
                )))
            })
            .clone()
    };

    // Subscribe to the room state, so that we see the first sync that we generate
    let rx = {
        let room = locked_room.read().await;
        room.channel.subscribe()
    };

    // Save the sender in our list of connected users.
    {
        let mut room = locked_room.write().await;
        room.add_viewer(&login)?;
    }

    // Catch any errors from the websocket loop and log them, but don't
    // propagate them, because we still want to clean up the room.
    match _room_websocket_loop(rx, socket, &locked_room, &login).await {
        Ok(_) => {}
        Err(e) => {
            tracing::error!("Error: {}", e);
        }
    }

    // After we finish reading from the websocket (ie, it's closed), clean up
    {
        let mut room = locked_room.write().await;
        room.remove_viewer(&login)?;
    }

    // If room is empty, mark the room for deletion, if there has been no
    // activity after 5 minutes, delete it. This means that an admin can have
    // some internet flakiness and the room will still be waiting for them.
    {
        let room = locked_room.read().await;
        if room.viewers.is_empty() {
            drop(room);
            let room_timeout = Duration::from_secs(5 * 60);
            tokio::time::sleep(room_timeout).await;
            let room = locked_room.read().await;
            if SystemTime::now().duration_since(room.last_activity)? >= room_timeout {
                tracing::info!("Cleaning up empty room");
                state.rooms.write().await.remove(&room.name);
            }
        }
    }

    Ok(())
}

async fn _room_websocket_loop(
    mut rx: tokio::sync::broadcast::Receiver<room::Room>,
    socket: WebSocket,
    locked_room: &Arc<RwLock<room::Room>>,
    login: &LoginArgs,
) -> anyhow::Result<()> {
    let (mut sender, mut receiver) = socket.split();
    let mut maybe_last_state = None;
    loop {
        tokio::select! {
            // If nothing is happening, keep the connection alive.
            _ = tokio::time::sleep(Duration::from_secs(30)) => {
                sender.send(Message::Ping(Bytes::new())).await?;
            },
            // Receive messages from client and send them to broadcast subscribers.
            state = receiver.next() => {
                let Some(msg) = state else { return Ok(()) };
                if let Message::Text(msg) = msg? {
                    let cmd = serde_json::from_str(&msg)?;
                    let mut room = locked_room.write().await;
                    room.command(login, &cmd)?;
                }
            },
            // Receive broadcast room updates and send text message to our client.
            state = rx.recv() => {
                let state = state?;
                let msg = if let Some(last_state) = maybe_last_state {
                    serde_json::to_string(&json_patch::diff(
                        &serde_json::to_value(&last_state)?,
                        &serde_json::to_value(&state)?,
                    ))?
                } else {
                    serde_json::to_string(&state)?
                };
                maybe_last_state = Some(state);
                sender.send(Message::Text(msg.into())).await?;
            },
        }
    }
}
