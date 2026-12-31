// The reference implementation of gRPC for Node against ours. See `the_reference_library_understands_us` in tests/grpc.rs:
//   mkdir D && cd D && npm i @grpc/grpc-js @grpc/proto-loader
//   REGISTR_GRPC_JS=D cargo test --test grpc -- --ignored reference
import fs from "node:fs"; import { createRequire } from "node:module";
const [dir, proto, what, a, b] = process.argv.slice(2);
const req = createRequire(dir + "/x.js"), grpc = req("@grpc/grpc-js"), loader = req("@grpc/proto-loader");
const { Shop } = grpc.loadPackageDefinition(loader.loadSync(proto, { longs: String, defaults: true })).shop.v1;
const wide = { "grpc.max_send_message_length": -1, "grpc.max_receive_message_length": -1 };
if (what == "ask") {
  const c = new Shop(a, grpc.credentials.createInsecure(), wide), out = [], who = new grpc.Metadata(); who.set("authorization", b);
  const go = (m, q, o = {}, w = who) => new Promise(y => c[m](q, w, o, (e, r) => y(e ? `${e.code} ${grpc.status[e.code]}` + (e.code == 4 ? "" : " " + e.details) : r)));
  const r = await go("Find", { id: "9007199254740993", what: "Ş" }); out.push(`${r.id} ${r.name} ${r.tags.length}`);
  out.push(await go("Find", { id: 5, what: "no" }), await go("Other", {}), await go("Find", { what: "fault" }), await go("Find", { what: "slow" }, { deadline: Date.now() + 300 }), await go("Find", {}, {}, new grpc.Metadata()), await go("Find", { what: "x".repeat(200000) }));
  out.push((await go("Find", { id: 3000000, what: "big" })).name.length);
  const every = s => new Promise(y => { const v = []; s.on("data", x => v.push(x.id + x.name)); s.on("error", e => y(v.join(" ") + "!" + e.code + " " + e.details)); s.on("end", () => y(v.join(" "))) });
  const put = s => { for (const id of [1, 2, 3]) s.write({ id }); s.end(); return s };
  out.push([await every(c.Watch({ id: 3, what: "ш" }, who)), await new Promise(y => put(c.Load(who, (e, r) => y(e ? e.details : r.id + " " + r.name)))), await every(put(c.Talk(who)))].join("|"));
  // all at once by one connection
  const all = await Promise.all([...Array(60)].map((_, k) => go("Find", { id: k })));
  out.push(`${all.filter((r, k) => r.id == k).length} из 60`);
  console.log(out.join("\n")); c.close();
} else {
  const find = ({ request: q }, done) => q.what == "no" ? done({ code: grpc.status.NOT_FOUND, details: "нет " + q.id + "%" }) : setTimeout(() => done(null, { id: q.id, name: "«" + q.what + "»", tags: ["a", "b"] }), q.what == "slow" ? 1500 : 0);
  const pem = fs.readFileSync(a), ports = [];
  for (const how of [grpc.ServerCredentials.createInsecure(), grpc.ServerCredentials.createSsl(null, [{ private_key: pem, cert_chain: pem }])]) {
    const s = new grpc.Server(wide); s.addService(Shop.service, { Find: find, Watch: s => { for (let id = 1; id <= s.request.id; id++) s.write({ id, name: s.request.what }); s.request.what == "no" ? s.emit("error", { code: 5, details: "нет" }) : s.end() }, Load: (s, done) => { let id = 0; s.on("data", q => id += Number(q.id)); s.on("end", () => done(null, { id })) }, Talk: s => { s.on("data", q => s.write({ id: q.id * 2 })); s.on("end", () => s.end()) } });
    ports.push(await new Promise((y, n) => s.bindAsync("127.0.0.1:0", how, (e, p) => e ? n(e) : y(p))));
  }
  console.log(ports.join(" "));
}
