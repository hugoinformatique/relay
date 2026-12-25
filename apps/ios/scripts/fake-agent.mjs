// Un faux agent, pour essayer la vraie liaison de l'iPhone sans serveur : TLS 1.3 auto-signé, code
// d'appairage à usage unique, jeton, flux d'événements. Il rend les réponses enregistrées de Demo/.
// Usage : node fake-agent.mjs <adresse> <port> <fichier où écrire le lien>
import { createHash, randomBytes, X509Certificate } from "node:crypto";
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { createServer } from "node:https";
import { connect, createServer as createDoor } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";

const [, , host = "127.0.0.1", port = "7410", output] = process.argv;
const demo = join(import.meta.dirname, "../Demo");
const folder = mkdtempSync(join(tmpdir(), "faux-agent-"));
execFileSync("openssl", ["req", "-x509", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:prime256v1", "-nodes", "-days", "2", "-subj", "/CN=relay", "-addext", `subjectAltName=IP:${host}`, "-keyout", join(folder, "key.pem"), "-out", join(folder, "cert.pem")], { stdio: "ignore" });
const [key, cert] = ["key.pem", "cert.pem"].map((name) => readFileSync(join(folder, name)));
const fingerprint = createHash("sha256").update(new X509Certificate(cert).raw).digest("hex");
let code = randomBytes(8).toString("hex").toUpperCase();
const token = randomBytes(32).toString("hex");
const read = (name) => JSON.parse(readFileSync(join(demo, `${name}.json`), "utf8"));
const refuse = (status, name) => ({ status, body: { error: { code: name, message: name } } });

function answer(method, path, body) {
  if (method === "POST" && path === "/v1/pairing/claim") {
    if (body.code !== code) return refuse(403, "pairing_refused");
    code = null;
    return { status: 200, body: { device_id: "iphone-essai", token } };
  }
  if (method !== "GET") return { status: 204 };
  const names = { "/v1/health": "health", "/v1/sessions": "sessions", "/v1/live": "live", "/v1/projects": "projects", "/v1/usage": "usage", "/v1/accounts": "accounts", "/v1/pulls": "pulls", "/v1/tools": "tools", "/v1/assistants": "assistants", "/v1/devices": "devices", "/v1/push": "push" };
  const chat = path.match(/^\/v1\/sessions\/([\w-]+)\/chat$/);
  const name = chat ? `chat-${chat[1]}` : names[path];
  return name ? { status: 200, body: read(name) } : refuse(404, "not_found");
}

const server = createServer({ key, cert, minVersion: "TLSv1.3" }, (request, response) => {
  let text = "";
  request.on("data", (chunk) => (text += chunk));
  request.on("end", () => {
    const path = new URL(request.url, "https://relay").pathname;
    const open = path === "/v1/pairing/claim";
    const { status, body } = request.headers.origin
      ? refuse(403, "origin_forbidden")
      : !open && request.headers.authorization !== `Bearer ${token}`
        ? refuse(401, "unauthorized")
        : answer(request.method, path, text ? JSON.parse(text) : {});
    console.log(request.method, path, status);
    response.writeHead(status, { "content-type": "application/json" });
    response.end(body === undefined ? undefined : JSON.stringify(body));
  });
});

const frame = (opcode, data) => Buffer.concat([Buffer.from([0x80 | opcode, data.length]), data]);
server.on("upgrade", (request, socket) => {
  if (request.headers.origin || request.headers.authorization !== `Bearer ${token}`) return socket.end("HTTP/1.1 401 Unauthorized\r\n\r\n");
  const accept = createHash("sha1").update(`${request.headers["sec-websocket-key"]}258EAFA5-E914-47DA-95CA-C5AB0DC85B11`).digest("base64");
  socket.write(`HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: ${accept}\r\n\r\n`);
  console.log("WS", request.url, "ouvert");
  socket.write(frame(1, Buffer.from(JSON.stringify({ type: "changed", topic: "sessions" }))));
  socket.on("error", () => {});
  socket.on("data", (data) => {
    // Un ping de contrôle, masqué par le client : rendre le même contenu.
    if ((data[0] & 0x0f) !== 9) return;
    const length = data[1] & 0x7f;
    const mask = data.subarray(2, 6);
    socket.write(frame(10, Buffer.from(data.subarray(6, 6 + length).map((byte, index) => byte ^ mask[index % 4]))));
    console.log("WS ping");
  });
});

// Une poignée de main refusée ne fait aucune requête : la noter, sinon l'essai reste muet.
server.on("tlsClientError", (error) => console.log("TLS refusé", error.code ?? error.message));
server.on("secureConnection", (socket) => console.log("TLS", socket.getProtocol(), socket.remoteAddress));

server.listen(Number(port), host, () => {
  const link = `relay://pair?v=1&host=${host}&port=${port}&fp=${fingerprint}&code=${code}&name=Serveur%20d%27essai`;
  if (output) writeFileSync(output, link);
  console.log("prêt", host, port);

  // Se présente à l'app comme le fait l'agent, quand un essai le demande en ouvrant ce port.
  let calls;
  createDoor((asking) => {
    asking.on("error", () => {}).end();
    clearInterval(calls);
    calls = setInterval(() => {
      const phone = connect(7411, host);
      phone.on("error", (error) => console.log("iPhone", error.code));
      phone.once("data", (greeting) => {
        if (greeting.toString() !== "relay-phone 1\n") return phone.destroy();
        phone.end(`${link}\n`);
        clearInterval(calls);
        console.log("présenté à l'iPhone");
      });
    }, 1000);
  }).listen(7412, host);
});
