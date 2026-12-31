import assert from "node:assert/strict";
import test from "node:test";
import worker from "./redirect.mjs";

for (const path of ["/", "/quickstart/?a=x%20y&b=1", "/sdk/SHA256SUMS", "//other.example/path"]) {
  test(`redirect ${path} to the canonical origin`, () => {
    const response = worker.fetch(new Request("http://agentd.chaliy.name" + path));
    assert.equal(response.status, 301);
    assert.equal(response.headers.get("location"), "https://everruns.com/agentd" + path);
  });
}
