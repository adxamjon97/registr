# Bench: 1C:Enterprise and Registr side by side

The same configuration, the same made-up data and the same questions in both systems.

1. `bench/make.sh /tmp/bench` puts the configuration together: `examples/savdo` and the common module `Стенд`.
2. Registr: `registr call /tmp/bench /tmp/bench.db Стенд.Пуск > registr.txt`.
3. 1C:Enterprise: load the folder into a new empty file infobase, then `1cv8c ENTERPRISE /F <base> /C "bench;2000;<file>"`.
4. `bench/compare.py 1c.txt registr.txt` shows first what is not equal, then the times.

Lines that begin with `=` must be equal: they are arithmetic, dates, sorting, balances, turnovers and sums. Lines with `~` are times
in milliseconds. A time is worth something only when both ran on one computer, three times each, with nothing else running.
