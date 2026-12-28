import { Client } from "./dist/index.js";
import assert from "node:assert/strict";

const app = new Client(process.env.AGENTD_URL, process.env.AGENTD_API_KEY);
const id = await app.createSession("bike-shop");
if (process.argv.includes("--verify")) {
  assert.ok((await app.agents()).length);
  assert.ok((await app.providers()).length);
  await app.writeFile(id, "notes.txt", "hello");
  await app.writeFile(id, "notes.txt", "updated", true);
  assert.equal((await app.readFile(id, "notes.txt")).content, "updated");
  await app.deleteFile(id, "notes.txt");
}
const turn = await app.send(id, "Are you open on Monday?");
assert.equal(turn.status, "completed");
const messages = await app.messages(id);
assert.equal(messages[0].role, "user");
console.log(messages.at(-1).content);
let done = false;
for await (const event of app.follow(id)) {
  console.log(event.type);
  if (event.type === "turn.completed") {
    done = true;
    break;
  }
}
assert.ok(done);
