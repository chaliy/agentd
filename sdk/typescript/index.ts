// Server-side client. Never send the controller key to a browser.
export type Event = {type: string; sequence?: number; data: Record<string, unknown>};
export type Message = {role: string; content: {type: string; text?: string}[]};
export type Turn = {status: string; messages: Message[]; error?: string; error_code?: string};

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

  private async request(path: string, body?: unknown, signal?: AbortSignal) {
    const headers: Record<string, string> = {"Content-Type": "application/json"};
    if (this.key) headers.Authorization = "Bearer " + this.key;
    const response = await fetch(this.url.replace(/\/+$/, "") + path, {
      method: body === undefined ? "GET" : "POST", redirect: "error",
      headers, body: JSON.stringify(body), signal: signal ?? AbortSignal.timeout(180000)
    });
    if (!response.ok) {
      const problem = await response.json().catch(() => null);
      throw new AgentdError(response.status, problem?.detail ?? response.statusText,
                            problem?.code, problem?.hint);
    }
    return response;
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
