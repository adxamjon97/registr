Registr talks to other programs over HTTP, through files and with devices. No external components are needed.

## An HTTP service: another program asks us

The server opens the HTTP services of a configuration:

```sh
registr http examples/savdo savdo.db 127.0.0.1:8080
curl -u Администратор http://127.0.0.1:8080/hs/stock/goods
```

The sample `savdo` has two addresses: `/hs/stock/version` and `/hs/stock/goods` (the stock as JSON).

- Sign in with the name and the password of a user of the base. A role gives the right to each method.
- Without a certificate `registr http` does not encrypt. Open it to the outside [behind nginx](/install/nginx.html) or with HTTPS of its own: `REGISTR_HTTP_CERT` and `REGISTR_HTTP_KEY`.
- A table of addresses, functions and faults: `registr openapi <configuration>`. With the name of a file it writes a description in OpenAPI 3.0 for Swagger and Postman, with `--check http://127.0.0.1:8080` it asks a server that works; only `GET` is called.

## An HTTP client: we ask others

With [HTTPСоединение](ref:HTTPСоединение) and [HTTPЗапрос](ref:HTTPЗапрос). A TLS certificate is always checked. [ПрочитатьJSON](ref:ПрочитатьJSON) reads the JSON of an answer.

## Signing in with a token

The user must have «Аутентификация токеном доступа» on. Name the issuer of the tokens once:

```sh
registr tokens examples/savdo savdo.db add https://id.example.ru my-base https://id.example.ru/jwks.json email email
```

A request then carries `Authorization: Bearer <token>`. Passwords go on working.

## Exchange

- Exchange plans (`ПланыОбмена`) remember what has changed and send only that. Tested between two bases of Registr, not yet compared with the real 1C.
- Formats: JSON, XML, CBOR. CBOR is smaller and faster to read.
- Mail is sent by SMTP. Reading of mail (POP3, IMAP) is not there yet.

## Devices

- [НарисоватьШтрихкод](ref:НарисоватьШтрихкод) draws bar codes: EAN, QR, DataMatrix.
- A scanner that works as a keyboard is known by itself; [ПоследовательныйПорт](ref:ПоследовательныйПорт) is for a COM port.
- Receipts: [ПринтерЧеков](ref:ПринтерЧеков), commands of ESC/POS, a network or a COM port.
- Labels: [ПринтерЭтикеток](ref:ПринтерЭтикеток), the languages TSPL, ZPL, EPL.
- Scales: [ПолучитьВесСВесов](ref:ПолучитьВесСВесов), a bar code with a weight: [РазобратьВесовойШтрихкод](ref:РазобратьВесовойШтрихкод).
- The customer screen: [ПоказатьПокупателю](ref:ПоказатьПокупателю). The window “Devices” sets all of them up.

> !All this is tested by programs, but not yet with a real scanner or a real receipt printer.

## Language models (MCP)

`registr mcp` opens a base to a program with a language model, for reading only, with the rights of a user you choose. In the settings of that program:

```json
{ "mcpServers": { "registr": { "command": "registr", "args": ["mcp", "/srv/conf", "/srv/registr.db"],
  "env": { "REGISTR_USER": "AI", "REGISTR_PASSWORD_FILE": "/srv/ai-password" } } } }
```

> !Make a separate user with few rights for it: what it sees may go to the provider of the model.
