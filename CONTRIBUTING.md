# Contributing / Как помочь проекту

Registr is developed in the open: tasks, decisions and code changes are in this repository.

1. Open an issue, or take one, before a large change. Small fixes can go straight to a pull request.
2. Branch from `main`: `feature/<name>` or `fix/<name>`. One change per pull request, with tests for the behaviour it changes.
3. Before the pull request: `cargo build --release && cargo test --release` and `cd studio && cargo test --release`.
4. `main` always builds. A change gets there only through a pull request whose checks are green.

- The plan is `TODO.md`; put the number of the task (`R-12`) into the pull request.
- Clean-room rule: no code, texts or pictures of 1C, no decompiling. Behaviour is taken from public documentation and from your own tests. Do not commit configurations you have no right to publish.
- Contributions are accepted under MIT OR Apache-2.0.

RU: разработка идёт открыто в этом репозитории: задача из `TODO.md`, ветка от `main`, pull request с тестами, зелёная проверка. Код и тексты 1С не копируем и не декомпилируем.
