use listenfd::ListenFd;
use actix::*;
use actix_files as fs;
use actix_web::{web, App, Error, HttpRequest, HttpResponse, HttpServer, middleware::Logger};
use actix_web_actors::ws;
use env_logger;
use rand::seq::SliceRandom;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use uuid::Uuid;

#[derive(Message)]
#[rtype(WebSocketConnectedResult)]
struct WebSocketConnected {
    addr: Recipient<WsEvent>,
    // None means: create a new room and join it
    room_id: Option<String>,
}

#[derive(Message)]
#[rtype(result = "()")]
struct WebSocketDisconnected {
    id: SessionId
}

struct PictionaryWebSocketSession {
    id: SessionId,
    room_id: String,
    // The room asked for in the URL; None when creating a new room
    requested_room_id: Option<String>,
    addr: Addr<PictionaryServer>
}

impl Actor for PictionaryWebSocketSession {
    type Context = ws::WebsocketContext<Self>;

    fn started(&mut self, context: &mut Self::Context) {
        println!("PictionaryWebSocketSession started");
        self.addr.send(WebSocketConnected {
            addr: context.address().recipient(),
            room_id: self.requested_room_id.clone(),
        })
        .into_actor(self)
        .then(|response, actor, context| {
            match response {
                Ok(response) => {
                    match response {
                        WebSocketConnectedResult::JoinedRoom { id, room_id, created } => {
                            actor.id = id;
                            actor.room_id = room_id.clone();
                            if created {
                                context.text(serde_json::json!({ "roomCreated": room_id }).to_string());
                            }
                        },
                        WebSocketConnectedResult::RoomNotFound => {
                            context.text(serde_json::to_string(&response).unwrap());
                            context.stop();
                        }
                    }
                },
                _ => context.stop()
            }
            fut::ready(())
        })
        .wait(context);
    }

    fn stopping(&mut self, _: &mut Self::Context) -> Running {
        println!("PictionaryWebSocketSession stopped");
        self.addr.do_send(WebSocketDisconnected { id: self.id });
        Running::Stop
    }
}

impl Handler<WsEvent> for PictionaryWebSocketSession {
    type Result = ();

    fn handle(&mut self, msg: WsEvent, context: &mut Self::Context) {
        context.text(serde_json::to_string(&msg).unwrap());
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, Message)]
#[serde(rename_all="camelCase")]
#[rtype(result = "()")]
enum WsEvent {
    PointCreated(Point),
    PathClosed,
    SkipWordStart,
    SkipWordCompleted(String),
    PathSet(Vec<Vec<Point>>),
    NewWord(String),
    NextRound,
    ClearPaths,
}

#[derive(Debug, Serialize, Message)]
#[rtype(result = "()")]
struct WsRoomEvent {
    room_id: String,
    session_id: SessionId,
    event: WsEvent
}

impl StreamHandler<Result<ws::Message, ws::ProtocolError>> for PictionaryWebSocketSession {
    fn handle(
        &mut self,
        msg: Result<ws::Message, ws::ProtocolError>,
        ctx: &mut Self::Context,
    ) {
        match msg {
            Ok(ws::Message::Ping(msg)) => ctx.pong(&msg),
            Ok(ws::Message::Text(text)) => {
                match serde_json::from_str::<WsEvent>(&text) {
                    Ok(event) => self.addr.do_send(WsRoomEvent {
                        room_id: self.room_id.clone(),
                        session_id: self.id,
                        event
                    }),
                    Err(e) => println!("Ignoring unparseable message {:?}: {}", text, e),
                }
            },
            Ok(ws::Message::Binary(bin)) => ctx.binary(bin),
            Ok(ws::Message::Close(_)) => ctx.stop(),
            Err(_) => ctx.stop(),
            _ => (),
        }
    }
}

async fn ws_handler(
    req: HttpRequest,
    stream: web::Payload,
    server: web::Data<Addr<PictionaryServer>>,
    info: web::Path<String>,
) -> Result<HttpResponse, Error> {
    println!("Opening socket for room: {:?}", info);
    let room_id = info.to_lowercase();
    ws::start(PictionaryWebSocketSession {
        id: Uuid::new_v4(),
        room_id: room_id.clone(),
        requested_room_id: Some(room_id),
        addr: server.get_ref().clone(),
    }, &req, stream)
}

async fn create_room_ws_handler(
    req: HttpRequest,
    stream: web::Payload,
    server: web::Data<Addr<PictionaryServer>>,
) -> Result<HttpResponse, Error> {
    println!("Opening socket to create a room");
    ws::start(PictionaryWebSocketSession {
        id: Uuid::new_v4(),
        room_id: String::new(),
        requested_room_id: None,
        addr: server.get_ref().clone(),
    }, &req, stream)
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct Point {
    x: u32,
    y: u32,
}

#[derive(Clone, Debug, Message, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
#[rtype(result = "()")]
struct PictionaryModel {
    current_word: String,
    used_words: Vec<String>,
    paths: Vec<Vec<Point>>,
    words: PictionaryWords,
    current_session_id: Option<SessionId>,
}

impl Default for PictionaryModel {
    fn default() -> PictionaryModel {
        let mut words = PictionaryWords::default();
        let current_word = words.easy.pop().unwrap();
        PictionaryModel {
            current_word,
            used_words: vec![],
            paths: vec![vec![]],
            words,
            current_session_id: None
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all="camelCase")]
struct PictionaryWords {
    easy: Vec<String>,
    hard: Vec<String>
}

fn strs_to_strings(xs: Vec<&str>) -> Vec<String> {
    xs.iter().map(|s| s.to_string()).collect()
}

impl Default for PictionaryWords {
    fn default() -> PictionaryWords {
        let mut rng = rand::thread_rng();
        let mut easy = strs_to_strings(vec!["Swing","Coat","Shoe","Ocean","Dog","Mouth","Milk","Duck","Skateboard","Bird","Mouse","Whale","Jacket","Shirt","Hippo","Beach","Egg","Cookie","Cheese","Skip","Drum","homework","glue","eraser","peace","panic","alarm","far","comfy","dripping","boring","hot","cold","parents","closet","laugh","falling","sleepover","calendar","sunscreen","panda","detention","hair","ice skating","afraid","dictionary","homerun","root beer float","hibernation","street sweeper","spitball","drinking fountain","imagination","Angry","Fireworks","Pumpkin","Baby","Flower","Rainbow","Beard","Flying saucer","Recycle","Bible","Giraffe","Sand castle","Bikini","Glasses","Snowflake","Book","High heel","Stairs","Bucket","Ice cream cone","Starfish","Bumble bee","Igloo","Strawberry","Butterfly","Lady bug","Sun","Camera","Lamp","Tire","Cat","Lion","Toast","Church","Mailbox","Toothbrush","Crayon","Night","Toothpaste","Dolphin","Nose","Truck","Egg","Olympics","Volleyball","Eiffel Tower","Peanut","half cardboard","oar","baby-sitter","drip","shampoo","point","time machine","yardstick","think","lace darts","world","avocado bleach","shower","curtain","extension cord dent","birthday lap","sandbox","bruise","quicksand","fog","gasoline","pocket","honk","sponge","rim","bride","wig","zipper","wag","letter opener","fiddle","water buffalo","pilot","brand pail","baguette","rib mascot","fireman","pole zoo sushi","fizz ceiling","fan bald","banister punk","post office","season","Internet","chess","puppet","chime","ivy"]);
        easy.shuffle(&mut rng);
        let mut hard = strs_to_strings(vec!["applause","application","avocato","award","badge","baggage","baker","barber","bargain","basket","bedbug","bettle","beggar","birthday","biscuit","bleach","blinds","bobsled","Bonnet","bookend","boundary","brain","bruise","bubble"]);
        hard.shuffle(&mut rng);
        PictionaryWords {
            easy,
            hard
        }
    }
}

type SessionId = Uuid;
struct PictionaryServer {
    sessions_by_id: HashMap<SessionId, Recipient<WsEvent>>,
    sessions_by_room_id: HashMap<String, Vec<SessionId>>, // room id / session ids
    models_by_room_id: HashMap<String, PictionaryModel>,
    room_by_session_id: HashMap<SessionId, String>,
}

impl Default for PictionaryServer {
    fn default() -> PictionaryServer {
        PictionaryServer {
            sessions_by_id: HashMap::new(),
            sessions_by_room_id: HashMap::new(),
            models_by_room_id: HashMap::new(),
            room_by_session_id: HashMap::new(),
        }
    }
}

impl Actor for PictionaryServer {
    type Context = Context<Self>;
}

#[derive(Serialize)]
enum WebSocketConnectedResult {
    JoinedRoom { id: SessionId, room_id: String, created: bool },
    RoomNotFound
}

impl<A, M> actix::dev::MessageResponse<A, M> for WebSocketConnectedResult
where
    A: Actor,
    M: Message<Result = WebSocketConnectedResult>,
{
    fn handle(self, ctx: &mut A::Context, tx: Option<actix::dev::OneshotSender<M::Result>>) {
        if let Some(tx) = tx {
            tx.send(self);
        }
    }
}


impl PictionaryServer {
    fn new_room_id(&self) -> String {
        let letters: Vec<char> = vec!['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i', 'j', 'k', 'l', 'm', 'n', 'o', 'p', 'q', 'r', 's', 't', 'u', 'v', 'w', 'x', 'y', 'z'];
        let mut rng = rand::thread_rng();
        loop {
            let room: String = letters.choose_multiple(&mut rng, 4).collect::<String>();
            if !self.sessions_by_room_id.contains_key(&room) {
                return room;
            }
        }
    }
}

// A room exists only while at least one session is in it: it is created
// together with its first session and removed when its last session leaves.
impl Handler<WebSocketConnected> for PictionaryServer {
    type Result = WebSocketConnectedResult;

    fn handle(&mut self, msg: WebSocketConnected, _: &mut Context<Self>) -> Self::Result {
        let id = Uuid::new_v4();
        match msg.room_id {
            None => {
                let room_id = self.new_room_id();
                println!("Creating room {}...", room_id);
                let mut model = PictionaryModel::default();
                model.current_session_id = Some(id);
                msg.addr.do_send(WsEvent::NewWord(model.current_word.clone()));
                msg.addr.do_send(WsEvent::PathSet(model.paths.clone()));
                self.models_by_room_id.insert(room_id.clone(), model);
                self.sessions_by_room_id.insert(room_id.clone(), vec![id]);
                self.sessions_by_id.insert(id, msg.addr);
                self.room_by_session_id.insert(id, room_id.clone());
                WebSocketConnectedResult::JoinedRoom { id, room_id, created: true }
            }
            Some(room_id) => {
                println!("Someone joined room with id: {:?}", room_id);
                // TODO: send player joined message to all sessions in room
                match (self.sessions_by_room_id.get_mut(&room_id), self.models_by_room_id.get(&room_id)) {
                    (Some(sessions), Some(model)) => {
                        sessions.push(id);
                        msg.addr.do_send(WsEvent::PathSet(model.paths.clone()));
                        self.sessions_by_id.insert(id, msg.addr);
                        self.room_by_session_id.insert(id, room_id.clone());
                        WebSocketConnectedResult::JoinedRoom { id, room_id, created: false }
                    }
                    _ => WebSocketConnectedResult::RoomNotFound,
                }
            }
        }
    }
}

impl Handler<WebSocketDisconnected> for PictionaryServer {
    type Result = ();

    fn handle(&mut self, msg: WebSocketDisconnected, _: &mut Self::Context) {
        println!("Someone disconnected");
        self.sessions_by_id.remove(&msg.id);
        let room_id = match self.room_by_session_id.remove(&msg.id) {
            Some(room_id) => room_id,
            None => return,
        };
        let sessions = match self.sessions_by_room_id.get_mut(&room_id) {
            Some(sessions) => sessions,
            None => return,
        };
        sessions.retain(|&x| x != msg.id);
        // TODO: maybe send message to room about disconnect
        if sessions.is_empty() {
            self.sessions_by_room_id.remove(&room_id);
            self.models_by_room_id.remove(&room_id);
            return;
        }
        // If the drawer left, hand the turn to the next remaining session
        if let Some(model) = self.models_by_room_id.get_mut(&room_id) {
            if model.current_session_id == Some(msg.id) {
                model.current_session_id = sessions.first().copied();
                if let Some(addr) = model.current_session_id.and_then(|next| self.sessions_by_id.get(&next)) {
                    addr.do_send(WsEvent::NewWord(model.current_word.clone()));
                }
            }
        }
    }
}

impl Handler<WsRoomEvent> for PictionaryServer {
    type Result = ();

    fn handle(&mut self, msg: WsRoomEvent, _: &mut Self::Context) {
        let model = self.models_by_room_id.get_mut(&msg.room_id).unwrap();
        let mut owner_responses = vec![];
        let mut responses = vec![];
        let session_ids: &Vec<SessionId> = self.sessions_by_room_id.get(&msg.room_id).unwrap();
        match &msg.event {
            WsEvent::PointCreated(point) => {
                model.paths.last_mut().unwrap().push(point.clone());
            },
            WsEvent::PathClosed => {
                model.paths.push(vec![]);
            },
            WsEvent::SkipWordStart => {
                model.current_word = model.words.easy.pop().unwrap_or_else(|| {
                    model.words = PictionaryWords::default();
                    model.words.easy.pop().unwrap()
                });
                owner_responses.push(WsEvent::SkipWordCompleted(model.current_word.clone()));

                model.paths.clear();
                model.paths.push(vec![]);
                responses.push(WsEvent::PathSet(model.paths.clone()));
            },
            WsEvent::NextRound => {
                // Pick a new drawing player
                let current_session_index = session_ids.iter().position(|&x| x == model.current_session_id.unwrap()).unwrap();
                let next_session_index = if current_session_index == session_ids.len() - 1 {
                    0
                } else {
                    current_session_index + 1
                };
                model.current_session_id = Some(session_ids[next_session_index]);

                // pick a new word
                model.current_word = model.words.easy.pop().unwrap_or_else(|| {
                    model.words = PictionaryWords::default();
                    model.words.easy.pop().unwrap()
                });
                owner_responses.push(WsEvent::NewWord(model.current_word.clone()));

                // clear the paths
                model.paths.clear();
                model.paths.push(vec![]);
                responses.push(WsEvent::PathSet(model.paths.clone()));
            },
            WsEvent::ClearPaths => {
                model.paths.clear();
                model.paths.push(vec![]);
            },
            _ => ()
        }
        for session_id in session_ids {
            if let Some(addr) = self.sessions_by_id.get(session_id) {
                if session_id != &msg.session_id {
                    addr.do_send(msg.event.clone());
                }
                for response in responses.iter() {
                    addr.do_send(response.clone());
                }
                if session_id == &model.current_session_id.unwrap() {
                    for response in owner_responses.iter() {
                        addr.do_send(response.clone());
                    }
                }
            }
        }
    }
}

#[actix_rt::main]
async fn main() -> std::io::Result<()> {
    std::env::set_var("RUST_LOG", "my_errors=debug,actix_web=info");
    std::env::set_var("RUST_BACKTRACE", "1");
    env_logger::init();

    let pictionary_server = PictionaryServer::default().start();
    let mut listenfd = ListenFd::from_env();
    let mut server = HttpServer::new(move || {
        App::new()
            .wrap(Logger::default())
            .data(pictionary_server.clone())
            .route("/api/v1/rooms/ws", web::get().to(create_room_ws_handler))
            .route("/api/v1/rooms/{roomId}/ws", web::get().to(ws_handler))
            .service(fs::Files::new("/", "../frontend/dist").index_file("index.html"))
    });

    let port = match std::env::var("PORT") {
        Ok(port) => port,
        Err(_) => "3000".to_string()
    };
    println!("Binding to port {}", port);
    server = if let Some(l) = listenfd.take_tcp_listener(0).unwrap() {
        server.listen(l)?
    } else {
        server.bind(format!("0.0.0.0:{}", port))?
    };

    server.run().await
}
