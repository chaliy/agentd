// Server-side client. Never send the controller key to a browser.
export type Event = {type: string; sequence?: number; data: Record<string, unknown>};
export type Message = {role: string; content: {type: string; text?: string}[]};
export type Turn = {text?: string; status: string; messages: Message[]; error?: string; error_code?: string};

export class AgentdError extends Error {
  constructor(public status: number, public detail: string, public code?: string, public hint?: string) {
    super(hint ? detail + " (" + hint + ")" : detail);
  }
}

function segment(id: string) {
  if (!id || id === "." || id === "..") throw new Error("invalid path segment");
  return encodeURIComponent(id);
}

export class Client {
  constructor(private url = "http://127.0.0.1:7700", private key?: string) {}

  private async request(path: string, body?: unknown, signal?: AbortSignal, method = body === undefined ? "GET" : "POST") {
    const headers: Record<string, string> = {"Content-Type": "application/json"};
    if (this.key) headers.Authorization = "Bearer " + this.key;
    const response = await fetch(this.url.replace(/\/+$/, "") + path, {
      method, redirect: "error",
      headers, body: JSON.stringify(body), signal: signal ?? AbortSignal.timeout(180000)
    });
    if (!response.ok) {
      const problem = await response.json().catch(() => null);
      throw new AgentdError(response.status, problem?.detail ?? response.statusText,
                            problem?.code, problem?.hint);
    }
    return response;
  }

  private async call(method: string, path: string, body?: unknown) {
    const response = await this.request(path, body, undefined, method);
    const data = await response.text();
    return data ? JSON.parse(data) : null;
  }

  async agents() { return (await this.call("GET", "/v1/agents")).data; }
  agent(name: string) { return this.call("GET", "/v1/agents/" + segment(name)); }
  push(name: string, definition: object) { return this.call("PUT", "/v1/agents/" + segment(name), definition); }
  deleteAgent(name: string) { return this.call("DELETE", "/v1/agents/" + segment(name)); }
  async providers() { return (await this.call("GET", "/v1/providers")).data; }
  putSecret(name: string, value: string | object) {
    return this.call("PUT", "/v1/secrets/" + segment(name), {value});
  }
  putProvider(name: string, settings: {driver: string; secret?: string; base_url?: string}) {
    return this.call("PUT", "/v1/providers/" + segment(name), settings);
  }
  deleteProvider(name: string) { return this.call("DELETE", "/v1/providers/" + segment(name)); }
  async models(name: string, refresh = false) {
    const result = await this.call("GET", "/v1/providers/" + segment(name) + "/models?refresh=" + refresh);
    return result.supported ? result.data : null;
  }
  cancel(id: string) { return this.call("POST", "/v1/sessions/" + segment(id) + "/cancel", {}); }
  start(id: string, text: string) {
    return this.call("POST", "/v1/sessions/" + segment(id) + "/messages", {text});
  }
  toolResults(id: string, results: {tool_call_id: string; result: unknown}[]) {
    return this.call("POST", "/v1/sessions/" + segment(id) + "/tool-results", {tool_results: results});
  }
  private file(id: string, path: string) {
    const parts = path.replace(/^\//, "").split("/");
    if (parts[0] === "_") throw new Error("reserved file endpoint");
    return "/v1/sessions/" + segment(id) + "/fs/" + parts.map(segment).join("/");
  }
  readFile(id: string, path: string) { return this.call("GET", this.file(id, path)); }
  writeFile(id: string, path: string, content: string, replace = false) {
    return this.call(replace ? "PUT" : "POST", this.file(id, path), {content});
  }
  deleteFile(id: string, path: string) { return this.call("DELETE", this.file(id, path)); }

  async *follow(id: string, after = 0, retries = 3, signal?: AbortSignal): AsyncGenerator<Event> {
    if (!Number.isSafeInteger(retries) || retries < 0) throw new RangeError("invalid retries");
    for (let attempt = 0; attempt <= retries; attempt++) {
      try {
        for await (const event of this.events(id, after, signal)) {
          yield event;
          after = Math.max(after, event.sequence ?? 0);
        }
      } catch (error) {
        if (signal?.aborted || attempt === retries ||
            !(error instanceof TypeError || (error instanceof DOMException && error.name === "TimeoutError"))) throw error;
      }
      if (attempt < retries) await new Promise(resolve => setTimeout(resolve, Math.min(250 * 2 ** attempt, 4000)));
    }
  }

  async createSession(agent: string): Promise<string> {
    return (await (await this.request("/v1/sessions", {agent_id: agent})).json()).id;
  }
  async send(id: string, text: string, signal?: AbortSignal): Promise<Turn> {
    const path = "/v1/sessions/" + segment(id) + "/messages?wait=true";
    return (await this.request(path, {text}, signal)).json();
  }
  async messages(id: string): Promise<Message[]> {
    const response = await this.request("/v1/sessions/" + segment(id) + "/messages");
    return (await response.json()).data;
  }
  async *events(id: string, after = 0, signal?: AbortSignal): AsyncGenerator<Event> {
    if (!Number.isSafeInteger(after) || after < 0) throw new RangeError("invalid sequence");
    const response = await this.request("/v1/sessions/" + segment(id) +
      "/sse?after_sequence=" + after, undefined, signal);
    const reader = response.body!.pipeThrough(new TextDecoderStream()).getReader();
    let buffer = "", event = "";
    let data: string[] = [];
    try {
      for (;;) {
        const chunk = await reader.read();
        if (chunk.done) return;
        buffer += chunk.value;
        const lines = buffer.split("\n");
        buffer = lines.pop()!;
        for (const raw of lines) {
          const line = raw.replace(/\r$/, "");
          if (!line) {
            if (event === "disconnecting") return;
            if (data.length && event !== "connected") yield JSON.parse(data.join("\n"));
            event = "";
            data = [];
          } else if (line.startsWith("event:")) event = line.slice(6).trim();
          else if (line.startsWith("data:")) data.push(line.slice(5).replace(/^ /, ""));
        }
      }
    } finally {
      await reader.cancel();
    }
  }
}
