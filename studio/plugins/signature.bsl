// Плагин: ru = 'Подпись автора'; uz = 'Muallif imzosi'; en = 'Signature of the author'
// Описание: ru = 'Ставит дату и имя автора над методом'; uz = 'Metod ustiga sana va muallif ismini qöyadi'; en = 'Puts the date and the name of the author above the method'
// Права: меняет модуль
// Клавиши: Ctrl+Alt+S
// Значок: pencil

Процедура ПриНажатии(Редактор) Экспорт
	Подпись = "// " + Формат(ТекущаяДата(), "ДЛФ=D") + ", " + Редактор.Автор;
	Редактор.ВставитьСтрокуВыше(Подпись);
КонецПроцедуры
