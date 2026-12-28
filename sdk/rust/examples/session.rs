use agentd_client::{Client, Error};
use std::env;

fn main() -> Result<(), Error> {
    let url = env::var("AGENTD_URL").unwrap_or_else(|_| "http://127.0.0.1:7700".into());
    let client = Client::new(&url, env::var("AGENTD_API_KEY").ok())?;
    if env::args().any(|arg| arg == "--resume-test") {
        let mut seen = Vec::new();
        client.follow("test", 0, 1, |event| {
            seen.push(event.sequence.unwrap());
            event.kind != "turn.completed"
        })?;
        assert_eq!(seen, [5, 8]);
        return Ok(());
    }
    let id = client.create_session("bike-shop")?;
    if env::args().any(|arg| arg == "--verify") {
        assert!(!client.agents()?.as_array().unwrap().is_empty());
        assert!(!client.providers()?.as_array().unwrap().is_empty());
        client.write_file(&id, "notes.txt", "hello", false)?;
        client.write_file(&id, "notes.txt", "updated", true)?;
        assert_eq!(client.read_file(&id, "notes.txt")?["content"], "updated");
        client.delete_file(&id, "notes.txt")?;
    }
    let turn = client.send(&id, "Are you open on Monday?")?;
    if turn["status"] != "completed" {
        return Err("turn failed".into());
    }
    for message in client.messages(&id)? {
        println!("{}", message["content"])
    }
    let mut completed = false;
    client.follow(&id, 0, 1, |event| {
        println!("{}", event.kind);
        completed = event.kind == "turn.completed";
        !completed
    })?;
    if !completed {
        return Err("stream ended before turn.completed".into());
    }
    Ok(())
}
