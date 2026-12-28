use agentd_client::{Client, Error};
use std::env;

fn main() -> Result<(), Error> {
    let url = env::var("AGENTD_URL").unwrap_or_else(|_| "http://127.0.0.1:7700".into());
    let client = Client::new(&url, env::var("AGENTD_API_KEY").ok())?;
    let id = client.create_session("bike-shop")?;
    let turn = client.send(&id, "Are you open on Monday?")?;
    if turn["status"] != "completed" {
        return Err("turn failed".into());
    }
    for message in client.messages(&id)? {
        println!("{}", message["content"])
    }
    let mut completed = false;
    client.events(&id, 0, |event| {
        println!("{}", event["type"]);
        completed = event["type"] == "turn.completed";
        !completed
    })?;
    if !completed {
        return Err("stream ended before turn.completed".into());
    }
    Ok(())
}
