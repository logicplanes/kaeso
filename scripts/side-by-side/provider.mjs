// A provider for `side-by-side.mjs`: answers Anthropic's messages with the model's name, at once or as a stream of as
// many parts, one a second, as the last message says. It takes the gateways' mail too, on port 2525, and shows it at /mail.
import { createServer } from "node:http";
import { createServer as listen } from "node:net";

let mail = "";

const event = (type, body) => `event: ${type}\ndata: ${JSON.stringify({ type, ...body })}\n\n`;

async function body(request) {
  const parts = [];
  for await (const part of request) parts.push(part);
  return JSON.parse(Buffer.concat(parts).toString("utf8"));
}

createServer(async (request, response) => {
  if (request.url === "/mail") return response.end(mail);
  if (request.method !== "POST" || !request.url.startsWith("/v1/messages")) return response.writeHead(404).end();
  const { model, stream, messages } = await body(request);
  const message = { id: "msg_1", type: "message", role: "assistant", model, stop_sequence: null };
  if (!stream) {
    response.writeHead(200, { "content-type": "application/json" });
    const content = [{ type: "text", text: model }];
    return response.end(JSON.stringify({ ...message, content, stop_reason: "end_turn", usage: { input_tokens: 20, output_tokens: 5 } }));
  }
  const parts = Number(/\d+/.exec(JSON.stringify(messages.at(-1).content))?.[0] ?? 1);
  response.writeHead(200, { "content-type": "text/event-stream" });
  response.write(event("message_start", { message: { ...message, content: [], stop_reason: null, usage: { input_tokens: 20, output_tokens: 1 } } }));
  response.write(event("content_block_start", { index: 0, content_block: { type: "text", text: "" } }));
  for (let part = 0; part < parts; part += 1) {
    response.write(event("content_block_delta", { index: 0, delta: { type: "text_delta", text: `part ${part} ` } }));
    await new Promise((done) => setTimeout(done, 1_000));
  }
  response.write(event("content_block_stop", { index: 0 }));
  response.write(event("message_delta", { delta: { stop_reason: "end_turn", stop_sequence: null }, usage: { output_tokens: parts } }));
  response.end(event("message_stop", {}));
}).listen(8080);

listen((socket) => {
  let inMessage = false;
  let left = "";
  const say = (line) => socket.write(`${line}\r\n`);
  say("220 mail");
  socket.on("error", () => {});
  socket.on("data", (data) => {
    const lines = (left + data).split("\r\n");
    left = lines.pop();
    for (const line of lines) {
      if (inMessage) {
        inMessage = line !== ".";
        // Long lines are folded, and "=" is written as a code, in quoted-printable.
        mail += line.endsWith("=") ? line.slice(0, -1).replaceAll("=3D", "=") : `${line.replaceAll("=3D", "=")}\n`;
        if (!inMessage) say("250 taken");
      } else if (/^DATA/i.test(line)) {
        inMessage = true;
        say("354 go on");
      } else if (/^QUIT/i.test(line)) {
        say("221 bye");
        socket.end();
      } else say("250 fine");
    }
  });
}).listen(2525);
