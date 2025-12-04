use axum::{
    extract::{Query, State},
    response::{sse::{Event, Sse}, IntoResponse},
    routing::get,
    Router,
    Json,
    serve
};
use futures::stream::Stream;
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap},
    net::SocketAddr,
    sync::{Arc, Mutex},
};
use tokio::sync::broadcast;
use tokio::net::TcpListener;

#[derive(Clone, Debug, Serialize)]
struct Player {
    name: String,
    score: i32
}

#[derive(Clone)]
struct Room {
    players: Vec<Player>,
    round_num: i32,
    words: Vec<String>,
    assignments: Assignments,
    tx: broadcast::Sender<String>,
}

#[derive(Serialize, Clone)]
#[serde(tag = "type")] // include the variant name in the serialized JSON
enum RoomEvent {
    // Join { player: String, room: String },
    Join { player: String },
    Kick { player: String, room: String },
    // RoundStart { room: String, assignments: Vec<(String, String)> },
    RoundStart { assignments: Vec<(String, String)>, round_num: i32, player: String },
    StartDeclaration { player: String },
    ShotsFired { player: String, players: Vec<Player> },
    Message { room: String, message: String },
}


#[derive(Serialize, Debug, Clone)]
struct Assignments {
    pairs: Vec<(String, String)>, // (player, word)
}

impl Room {
    fn new() -> Self {
        let (tx, _rx) = broadcast::channel(100);
        Self {
            players: vec![],
            round_num: 0,
            words: vec![],
            assignments: Assignments::new(),
            tx,
        }
    }
}

use rand::seq::SliceRandom;
use rand::thread_rng;

impl Assignments {
    fn new() -> Self {
        Self { pairs: Vec::new() }
    }

    fn assign_random_words(&mut self, words: &[String], players: &[Player]) {
        if words.len() < 2 {
            panic!("Need at least 2 words to assign players");
        }

        let mut rng = thread_rng();

        // Pick two random words
        let chosen_words: Vec<&String> = words.choose_multiple(&mut rng, 2).collect();
        let word1 = chosen_words[0].clone();
        let word2 = chosen_words[1].clone();

        // Shuffle players
        let mut shuffled_players = players.to_vec();
        shuffled_players.shuffle(&mut rng);

        let half = (shuffled_players.len() + 1) / 2; // round up if odd number

        // Assign first half to word1, second half to word2
        for player in shuffled_players.iter().take(half) {
            self.pairs.push((player.name.clone(), word1.clone()));
        }
        for player in shuffled_players.iter().skip(half) {
            self.pairs.push((player.name.clone(), word2.clone()));
        }
    }

    fn remove_player(&mut self, player: &str) {
        self.pairs.retain(|(p, _)| p != player);
    }
}


#[derive(Clone)]
struct AppState {
    rooms: Arc<Mutex<HashMap<String, Room>>>, // global mutex
}

#[derive(Serialize)]
struct RoomStateView {
    round_num: i32,
    players: Vec<Player>,
    word_list: Vec<String>,
}

#[derive(Deserialize)]
struct JoinParams {
    name: String,
    room: String,
}

#[derive(Deserialize)]
struct KickParams {
    name: String,
    room: String,
}

#[derive(Deserialize)]
struct StartRoundParams {
    name: String,
    room: String,
}

#[derive(Deserialize)]
struct StartDeclarationParams {
    name: String,
    room: String,
}

#[derive(Deserialize)]
struct ShotsFiredParams {
    name: String,
    room: String,
}

use tower_http::cors::{CorsLayer, Any};


// ========================= Handlers =========================

async fn join_handler(
    State(state): State<AppState>,
    Query(params): Query<JoinParams>,
) -> Json<RoomStateView> {
    let mut rooms = state.rooms.lock().unwrap();
    let room = rooms.entry(params.room.clone()).or_insert_with(Room::new);
    
    if !room.players.iter().any(|p| p.name == params.name) {
        room.players.push(Player {name: params.name.clone(),score: 0});
    }

    let event = RoomEvent::Join { // what everyone in the room sees when a player joins
        player: params.name.clone(),
    };

    let json = serde_json::to_string(&event).unwrap();

    let _ = room.tx.send(json); // ** where the event message is sent through sse to clients **

    let view = RoomStateView { // what the joining player sees
        round_num: room.round_num,
        players: room.players.clone(),
        word_list: room.words.clone(),
    };

    Json(view)
}

async fn kick_handler(
    State(state): State<AppState>,
    Query(params): Query<KickParams>,
) -> impl IntoResponse {
    let mut rooms = state.rooms.lock().unwrap();

    if let Some(room) = rooms.get_mut(&params.room) {
        if let Some(pos) = room.players.iter().position(|n| n.name == params.name) {
            room.players.remove(pos);
            room.assignments.remove_player(&params.name);

            // let json = serde_json::to_string(&event).unwrap();

            println! ("{}", format!("KICK, {}, {}", params.name, params.room));
            let _ = room.tx.send(format!("KICK, {}, {}", params.name, params.room));

            return format!(
                "{} removed. Room {} now has members: {:?}",
                params.name, params.room, room.players
            );
        } else {
            return format!("{} is not in room {}", params.name, params.room);
        }
    }

    format!("Room {} does not exist", params.room)
}

async fn start_round_handler(
    State(state): State<AppState>,
    Query(params): Query<StartRoundParams>,
) -> impl IntoResponse {
    let mut rooms = state.rooms.lock().unwrap();

    if let Some(room) = rooms.get_mut(&params.room) {
        room.round_num += 1;

        room.words = vec![
            "apple", "banana", "cherry", "date", "elderberry", "fig", "grape",
            "honeydew", "kiwi", "lemon", "mango", "nectarine", "orange", "papaya",
            "quince", "raspberry", "strawberry", "tangerine"
        ]
        .into_iter()
        .map(String::from)
        .collect();

        room.assignments = Assignments::new();
        room.assignments.assign_random_words(&room.words, &room.players);
        let event = RoomEvent::RoundStart {
            // room: params.room.clone(),
            assignments: room.assignments.pairs.clone(),
            round_num: room.round_num,
            player: params.name.clone(),
        };

        let json = serde_json::to_string(&event).unwrap();
        println! ("{}",json);
        let _ = room.tx.send(json);

        format!("Round started in room {}! Round number: {} Assignments: {:?}", params.room, room.round_num, room.assignments)
    } else {
        format!("Room {} does not exist", params.room)
    }
}

async fn start_declaration_handler(
    State(state): State<AppState>,
    Query(params): Query<StartDeclarationParams>,
) -> impl IntoResponse {
    let mut rooms = state.rooms.lock().unwrap();

    if let Some(room) = rooms.get_mut(&params.room) {
        let event = RoomEvent::StartDeclaration {
            player: params.name.clone(),
        };
        let json = serde_json::to_string(&event).unwrap();
        println! ("{}",json);
        let _ = room.tx.send(json);
        format!("Declaration started by {} in room {}!", params.name, params.room)
    } else {
        format!("Room {} does not exist", params.room)
    }
}

async fn shots_fired_handler (
    State(state): State<AppState>,
    Query(params): Query<ShotsFiredParams>,
) -> impl IntoResponse {
    let mut rooms = state.rooms.lock().unwrap();
    if let Some(room) = rooms.get_mut(&params.room) {
        let mut winning_word = String::new();
        for (name, word) in &room.assignments.pairs {
            if name == &params.name {
                winning_word = word.clone();
                break;
            }
        }
        if winning_word.is_empty() {
            return format!("Player {} has no assigned word in room {}", params.name, params.room);
        }
        let mut winners = vec![];
        for (name, word) in &room.assignments.pairs {
            if word == &winning_word {
                winners.push(name.clone());
            }
        }
        if winners.is_empty() {
            return format!("No winners found for word {} in room {}", winning_word, params.room);
        }
        for player in &mut room.players {
            if winners.contains(&player.name) {
                player.score += 1;
            }
        }
        println!("Winners for word {}: {:?}", winning_word, winners);
        let event = RoomEvent::ShotsFired {
            player: params.name.clone(),
            players: room.players.clone(),
        };
        
        let json = serde_json::to_string(&event).unwrap();
        println! ("{}",json);
        let _ = room.tx.send(json);
        format!("Shots fired by {} in room {}!", params.name, params.room)
    } else {
        format!("Room {} does not exist", params.room)
    }
}

async fn events_handler(
    State(state): State<AppState>,
    Query(params): Query<JoinParams>,
) -> Sse<impl Stream<Item = Result<Event, axum::Error>>> {
    let rooms = state.rooms.lock().unwrap();
    
    let mut rx_opt = rooms.get(&params.room).map(|room| room.tx.subscribe());

    let stream = async_stream::stream! {
        if let Some(mut rx) = rx_opt.take() {
            // Room exists, yield messages as they arrive
            while let Ok(msg) = rx.recv().await {
                yield Ok(Event::default().data(msg));
            }
        } else {
            // Room doesn't exist, yield a single message
            yield Ok(Event::default().data(format!(" Room {} does not exist", params.room)));
        }
    };

    Sse::new(stream)
}

// ========================= Main =========================

#[tokio::main]
async fn main() {
    let state = AppState {
        rooms: Arc::new(Mutex::new(HashMap::new())),
    };
    let cors = CorsLayer::new()
    .allow_origin(Any)  
    .allow_methods(Any)
    .allow_headers(Any);


    
    let app = Router::new()
    .route("/events", get(events_handler))
    .route("/join", get(join_handler))
    .route("/kick", get(kick_handler))
    .route("/start_round", get(start_round_handler))
    .route("/start_declaration", get(start_declaration_handler))
    .route("/shots_fired", get(shots_fired_handler)) 
    .with_state(state)
    .layer(cors);

    let addr = SocketAddr::from(([127, 0, 0, 1], 3000));
    println!("Server running at http://{}/", addr);


    let listener = TcpListener::bind(addr).await.unwrap();
    serve(listener, app).await.unwrap();
}