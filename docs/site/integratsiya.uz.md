Registr boşqa dasturlar bilan HTTP, fayllar va qurilmalar orqali ulanadi. Taşqi komponenta kerak emas.

## HTTP servis: boşqa dastur bizdan söraydi

Konfiguratsiyadagi HTTP-servisni server oçadi:

```sh
registr http examples/savdo savdo.db 127.0.0.1:8080
curl -u Администратор http://127.0.0.1:8080/hs/stock/goods
```

`savdo` namunasida ikkita manzil bor: `/hs/stock/version` va `/hs/stock/goods` (qoldiqlar, JSON).

- Kiriş: baza foydalanuvçisining nomi va paroli. Har metodga rol orqali huquq beriladi.
- `registr http` sertifikatsiz şifrlamaydi. Taşqariga [nginx orqali](/install/nginx.html) yoki öz HTTPS i bilan oçing: `REGISTR_HTTP_CERT` va `REGISTR_HTTP_KEY`.
- Manzillar, funksiyalar va xatolar jadvali: `registr openapi <konfiguratsiya>`. Fayl nomi berilsa, Swagger va Postman uçun OpenAPI 3.0 tavsifini yozadi, `--check http://127.0.0.1:8080` bilan işlab turgan serverni sinaydi; faqat `GET` çaqiriladi.

## HTTP mijoz: biz boşqadan söraymiz

[HTTPСоединение](ref:HTTPСоединение) va [HTTPЗапрос](ref:HTTPЗапрос) bilan. TLS sertifikati doim tekşiriladi. Javobdagi JSON'ni [ПрочитатьJSON](ref:ПрочитатьJSON) öqiydi.

## Token bilan kiriş

Foydalanuvçida «Аутентификация токеном доступа» yoqilgan bölsin. Tokenni kim berişini bir marta tanitasiz:

```sh
registr tokens examples/savdo savdo.db add https://id.example.ru my-base https://id.example.ru/jwks.json email email
```

Keyin sörovda `Authorization: Bearer <token>` turadi. Usiz ham işlaydi: parol bilan.

## Almaşinuv

- Rejalar (`ПланыОбмена`) nima özgarganini eslab qoladi va faqat şuni yuboradi. Ikki Registr bazasi orasida sinalgan, haqiqiy 1C bilan hali sinalmagan.
- Format: JSON, XML, CBOR. CBOR faylni kiçraytiradi va tez öqiladi.
- Poçta: SMTP orqali yuboriladi. Kelgan xatlarni (POP3, IMAP) öqiş hali yöq.

## Qurilmalar

- Ştrix-kod çiziş: [НарисоватьШтрихкод](ref:НарисоватьШтрихкод), EAN, QR, DataMatrix.
- Skaner: klaviatura kabi işlaydigani özi taniladi, COM-portdagisi [ПоследовательныйПорт](ref:ПоследовательныйПорт) bilan ulanadi.
- Çek: [ПринтерЧеков](ref:ПринтерЧеков), ESC/POS buyruqlari, tarmoq yoki COM-port.
- Yorliq: [ПринтерЭтикеток](ref:ПринтерЭтикеток), TSPL, ZPL, EPL tillari.
- Tarozi: [ПолучитьВесСВесов](ref:ПолучитьВесСВесов), vaznli ştrixkod: [РазобратьВесовойШтрихкод](ref:РазобратьВесовойШтрихкод).
- Xaridor ekrani: [ПоказатьПокупателю](ref:ПоказатьПокупателю). Hammasini «Qurilmalar» oynasi sozlaydi.

> !Bular dasturiy sinovdan ötgan, lekin haqiqiy skaner va çek printerida hali sinalmagan.

## Sun'iy intellekt (MCP)

`registr mcp` AI dasturiga bazani faqat öqiş uçun oçadi, tanlangan foydalanuvçining huquqlari bilan. Dasturning sozlamasida:

```json
{ "mcpServers": { "registr": { "command": "registr", "args": ["mcp", "/srv/conf", "/srv/registr.db"],
  "env": { "REGISTR_USER": "AI", "REGISTR_PASSWORD_FILE": "/srv/ai-password" } } } }
```

> !AI uçun alohida, kam huquqli foydalanuvçi oçing: u körgan narsa AI provayderiga ketişi mumkin.
