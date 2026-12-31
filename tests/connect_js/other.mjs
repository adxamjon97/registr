// The official implementation of Connect against ours. See `the_official_library_understands_us` in tests/connect.rs:
//   mkdir D && cd D && npm i @connectrpc/connect @connectrpc/connect-node @bufbuild/protobuf @bufbuild/buf
//   REGISTR_CONNECT_JS=D cargo test --test connect -- --ignored official
import http from "node:http"; import http2 from "node:http2"; import fs from "node:fs"; import { execFileSync } from "node:child_process"; import { createRequire } from "node:module"; import { pathToFileURL } from "node:url";
const [dir, proto, url, auth] = process.argv.slice(2);
const req = createRequire(dir + "/x.js"), load = async n => import(pathToFileURL(req.resolve(n)));
const { createClient, ConnectError, Code } = await load("@connectrpc/connect"), { createConnectTransport, createGrpcTransport, connectNodeAdapter } = await load("@connectrpc/connect-node");
const { fromBinary, createFileRegistry } = await load("@bufbuild/protobuf"), { FileDescriptorSetSchema } = await load("@bufbuild/protobuf/wkt");
const w = fs.mkdtempSync(dir + "/w"); fs.writeFileSync(w + "/shop.proto", fs.readFileSync(proto));
execFileSync(dir + "/node_modules/.bin/buf", ["build", "-o", "x.binpb"], { cwd: w, stdio: "inherit" });
const Shop = createFileRegistry(fromBinary(FileDescriptorSetSchema, fs.readFileSync(w + "/x.binpb"))).getService("shop.v1.Shop");
if (url) {
  const out = [];
  for (const [make, useBinaryFormat] of [[createConnectTransport, true], [createConnectTransport, false], [createGrpcTransport, true], [createGrpcTransport, false]]) {
    const c = createClient(Shop, make({ httpVersion: make == createGrpcTransport ? "2" : "1.1", baseUrl: url, useBinaryFormat, interceptors: [n => r => { r.header.set("Authorization", auth); return n(r) }] }));
    const r = await c.find({ id: 9007199254740993n, what: "Ş" }); out.push(`${r.id} ${r.name} ${r.tags.length}`);
    for (const [m, a, o] of [["find", { id: 5n, what: "no" }], ["other", {}], ["find", { what: "fault" }], ["find", { what: "slow" }, { timeoutMs: 300 }]])
      out.push(await c[m](a, o).then(() => "?", e => { e = ConnectError.from(e); return `${Code[e.code]}: ${e.rawMessage}` }));
    const ids = async function* () { for (const id of [1n, 2n, 3n]) yield { id } }, all = async s => { const v = []; try { for await (const x of s) v.push(`${x.id}${x.name}`) } catch (e) { e = ConnectError.from(e); v.push(`${Code[e.code]}: ${e.rawMessage}`) } return v.join(" ") };
    const l = await c.load(ids());
    out.push([await all(c.watch({ id: 3n, what: "ш" })), `${l.id} ${l.name}`, await all(c.watch({ what: "no" })), make == createGrpcTransport ? await all(c.talk(ids())) : "2 4 6"].join("|"));
  }
  console.log(out.join("\n")); process.exit(0);
} else {
  const handler = connectNodeAdapter({ routes: r => r.service(Shop, {
    find: async q => { if (q.what == "no") throw new ConnectError("нет " + q.id, Code.NotFound); if (q.what == "slow") await new Promise(r => setTimeout(r, 1500)); return { id: q.id, name: "«" + q.what + "»", tags: ["a", "b"] } },
    async *watch(q) { for (let id = 1n; id <= q.id; id++) yield { id, name: q.what }; if (q.what == "no") throw new ConnectError("нет " + q.id, Code.NotFound) },
    load: async s => { let id = 0n; for await (const q of s) id += q.id; return { id } }, async *talk(s) { for await (const q of s) yield { id: q.id * 2n } } }) });
  const one = http.createServer(handler).listen(0, "127.0.0.1", () => { const two = http2.createServer(handler).listen(0, "127.0.0.1", () => console.log(one.address().port, two.address().port)) });
}
