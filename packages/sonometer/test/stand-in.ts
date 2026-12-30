// Test help: a server on this machine in the place of Cloudflare, over HTTPS with
// a certificate that is made anew each time. No key is kept anywhere.
import { generateKeyPairSync, sign } from "node:crypto";
import { once } from "node:events";
import type { IncomingHttpHeaders, IncomingMessage, ServerResponse } from "node:http";
import { createServer } from "node:https";
import type { AddressInfo } from "node:net";
import type { Address, SignIn } from "../src/cloudflare.ts";

/** Invented ones, in the right form. */
export const SIGN_IN: SignIn = {
  account: "0123456789abcdef0123456789abcdef",
  token: "an-invented.token/of_the+tests=1",
};

export type Received = { method: string; path: string; headers: IncomingHttpHeaders; body: string };

/** What is needed of a test. The gate takes a file that names `node:test` for one. */
export type Test = { after(what: () => void): void };

type Answers = (response: ServerResponse, received: Received, number: number) => void;

export type StandIn = { address: Address; received: Received[] };

/** `answers` gets each request with its number, from 1. */
export async function standIn(t: Test, answers: Answers): Promise<StandIn> {
  const received: Received[] = [];
  const { key, cert } = certificate();
  const listener = async (request: IncomingMessage, response: ServerResponse) => {
    let body = "";
    for await (const chunk of request.setEncoding("utf8")) body += chunk;
    const { method = "", url: path = "", headers } = request;
    const it = { method, path, headers, body };
    received.push(it);
    answers(response, it, received.length);
  };
  const server = createServer({ key, cert }, (request, response) => {
    // One that is cut has nobody to answer.
    listener(request, response).catch(() => {});
  });
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  t.after(() => {
    server.closeAllConnections();
    server.close();
  });
  const { port } = server.address() as AddressInfo;
  return { address: { origin: `https://127.0.0.1:${port}`, ca: cert }, received };
}

export function json(response: ServerResponse, status: number, body: unknown, headers = {}): void {
  response.writeHead(status, { "content-type": "application/json", ...headers });
  response.end(typeof body === "string" ? body : JSON.stringify(body));
}

/** An answer in the form of Cloudflare's chat completions. */
export const chat = (model: string, text: string, input = 10, output = 5) => ({
  ...{ id: "chat-1", object: "chat.completion", created: 1, model },
  choices: [{ index: 0, message: { role: "assistant", content: text }, finish_reason: "stop" }],
  usage: { prompt_tokens: input, completion_tokens: output, total_tokens: input + output },
});

// What follows writes a certificate by hand, because Node can only read them.

function der(tag: number, ...parts: Uint8Array[]): Buffer {
  const content = Buffer.concat(parts);
  const { length } = content;
  const size =
    length < 0x80 ? [length] : length < 0x100 ? [0x81, length] : [0x82, length >> 8, length & 0xff];
  return Buffer.concat([Buffer.from([tag, ...size]), content]);
}

const sequence = (...parts: Uint8Array[]) => der(0x30, ...parts);
const id = (hex: string) => der(0x06, Buffer.from(hex, "hex"));

/** For 127.0.0.1, signed by itself, and good for the day around now. */
function certificate(): { key: string; cert: string } {
  const { privateKey, publicKey } = generateKeyPairSync("ec", { namedCurve: "P-256" });
  const name = sequence(der(0x31, sequence(id("550403"), der(0x0c, Buffer.from("A stand-in")))));
  const day = (from: number) => {
    const at = new Date(Date.now() + from * 86_400_000).toISOString();
    return der(0x18, Buffer.from(`${at.replace(/\D/g, "").slice(0, 14)}Z`));
  };
  const ecdsa = sequence(id("2a8648ce3d040302"));
  const address = der(0x04, sequence(der(0x87, Buffer.from([127, 0, 0, 1]))));
  const mayCertify = der(0x04, sequence(der(0x01, Buffer.from([0xff]))));
  const content = sequence(
    der(0xa0, der(0x02, Buffer.from([2]))),
    der(0x02, Buffer.from([1])),
    ...[ecdsa, name, sequence(day(-1), day(1)), name],
    publicKey.export({ type: "spki", format: "der" }),
    der(0xa3, sequence(sequence(id("551d11"), address), sequence(id("551d13"), mayCertify))),
  );
  const signature = der(0x03, Buffer.from([0]), sign("sha256", content, privateKey));
  const text = sequence(content, ecdsa, signature).toString("base64");
  return {
    key: privateKey.export({ type: "pkcs8", format: "pem" }).toString(),
    cert: `-----BEGIN CERTIFICATE-----\n${text}\n-----END CERTIFICATE-----\n`,
  };
}
