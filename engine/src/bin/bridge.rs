//! For development: the engine behind http://127.0.0.1:5197, so that the
//! interface can be tried in a browser (`npm run dev`).
use klab_engine::api::App;
use tiny_http::{Header, Response, Server};

fn main() {
    let server = Server::http("127.0.0.1:5197").expect("port 5197 is taken");
    let app = App::default();
    println!("kLab engine on 127.0.0.1:5197");
    for mut q in server.incoming_requests() {
        // A page of another site cannot send this type without asking first.
        let is_json = q.headers().iter().any(|h| h.field.equiv("Content-Type") && h.value.as_str().starts_with("application/json"));
        let op = q.url().trim_start_matches("/api/").to_string();
        let args = serde_json::from_reader(q.as_reader()).unwrap_or_default();
        let (code, body) = match if is_json { app.call(&op, args) } else { Err("Send JSON.".into()) } {
            Ok(v) => (200, v.to_string()),
            Err(e) => (400, serde_json::json!(e).to_string()),
        };
        let kind = Header::from_bytes("Content-Type", "application/json").unwrap();
        let _ = q.respond(Response::from_string(body).with_status_code(code).with_header(kind));
    }
}
