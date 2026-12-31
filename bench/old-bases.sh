#!/bin/sh
# Bases of earlier releases must open in this one with the same data: old-bases.sh <registr> <unpacked old release>…
# Every old program fills a base of its own, this program opens it, and the same queries must give the same answers.
set -eu
here=$(cd "$(dirname "$0")" && pwd); fresh=$(realpath "$1"); shift
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
REGISTR_LANG=ru; export REGISTR_LANG

ask() { # program, base: every table a person would miss
  while IFS= read -r query; do echo "== $query"; "$1" query "$work/cfg" "$2" "$query" 2>&1; done <<'Q'
ВЫБРАТЬ Товары.Код КАК Код, Товары.Наименование КАК Наименование, Товары.ПометкаУдаления КАК Пометка ИЗ Справочник.Товары КАК Товары УПОРЯДОЧИТЬ ПО Код
ВЫБРАТЬ Документы.Номер КАК Номер, Документы.Дата КАК Дата, Документы.Проведен КАК Проведен, Документы.СуммаДокумента КАК Сумма ИЗ Документ.Реализация КАК Документы УПОРЯДОЧИТЬ ПО Номер
ВЫБРАТЬ Строки.Ссылка.Номер КАК Номер, Строки.НомерСтроки КАК Строка, Строки.Товар.Код КАК Товар, Строки.Количество КАК Количество, Строки.Сумма КАК Сумма ИЗ Документ.Реализация.Товары КАК Строки УПОРЯДОЧИТЬ ПО Номер, Строка
ВЫБРАТЬ Остатки.Товар.Код КАК Код, Остатки.КоличествоОстаток КАК Количество, Остатки.СтоимостьОстаток КАК Стоимость ИЗ РегистрНакопления.ОстаткиТоваров.Остатки КАК Остатки УПОРЯДОЧИТЬ ПО Код
ВЫБРАТЬ Обороты.Период КАК Месяц, Обороты.СуммаОборот КАК Сумма ИЗ РегистрНакопления.Продажи.Обороты(, , Месяц) КАК Обороты УПОРЯДОЧИТЬ ПО Месяц
Q
}

for release in "$@"; do
  name=$(basename "$release"); rm -rf "$work/cfg"; cp -r "$release/examples/savdo" "$work/cfg"
  cp -r "$here/cfg/CommonModules" "$work/cfg/"
  sed -i 's/Документов = 2000/Документов = 200/' "$work/cfg/CommonModules/Стенд/Ext/Module.bsl"
  sed -i 's|<CommonModule>Торговля</CommonModule>|&<CommonModule>Стенд</CommonModule>|' "$work/cfg/Configuration.xml"
  "$release/registr" call "$work/cfg" "$work/$name.db" Стенд.Пуск > "$work/$name.log" 2>&1 || { cat "$work/$name.log"; exit 1; }
  ask "$release/registr" "$work/$name.db" > "$work/before"
  ask "$fresh" "$work/$name.db" > "$work/after"
  cmp "$work/before" "$work/after" || { diff "$work/before" "$work/after" | head -20; echo "$name: ответы разные"; exit 1; }
  "$fresh" check "$work/cfg" "$work/$name.db"
  ls "$work" | grep -q "^$name.до-" || { echo "$name: нет копии перед обновлением"; exit 1; }
  echo "$name: ответы одинаковые, строк $(wc -l < "$work/after")"
done
