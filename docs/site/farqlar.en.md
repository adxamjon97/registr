Registr runs a 1C configuration without the 1C platform. This page tells what works the same, what is missing and what is better.

> !Registr is an early version: do not keep real accounting in it. Of 202 questions on arithmetic, dates, sorting, balances and sums, 186 got the same answer as in 1C:Enterprise 8.5.4.2072. Eight were refused by 1C itself, six differ in the last digits of long fractions, two in the order of words that differ only by a capital letter.

## Works the same

- The language: modules in Russian and in English.
- The query language: virtual and temporary tables, `ИТОГИ`, batches.
- Catalogs, documents, registers, reports (data composition), forms, roles and scheduled jobs.
- Files of a configuration: the XML dump. `edtconv` turns `.cf` files and EDT projects into it.

## Not there yet

- An application server: the program with a window opens the base itself; the server is for HTTP services and windows in a browser, and there is no cluster of servers.
- Distributed bases.
- Reading of mail (POP3, IMAP).
- What is not supported is not passed over in silence: you get an error.

## Better

- No licence keys: the code is open, MIT or Apache 2.0.
- The same on Windows and Linux, macOS is planned. A small shop keeps its base in one SQLite file, a large one in PostgreSQL.
- Bar codes, receipt printers and COM ports are in the platform, without external components.
- The window speaks Uzbek, Russian and English.
- Code may be written in Uzbek, too; for 1C `registr translate` turns it into Russian or English.
