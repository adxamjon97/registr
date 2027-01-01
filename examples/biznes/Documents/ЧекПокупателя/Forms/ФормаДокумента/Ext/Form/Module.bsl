// A receipt is made by the till only, here it is looked at.
&НаСервере
Процедура ПриСозданииНаСервере(Отказ, СтандартнаяОбработка)
  ТолькоПросмотр = Истина;
  Если Не ЗначениеЗаполнено(Объект.Ссылка) Тогда
    Отказ = Истина;
    Сообщить(НСтр("ru = 'Чек пробивают в окне «Касса»'; uz = 'Çek «Kassa» oynasida uriladi'; en = 'A receipt is made in the window «Till»'"));
  КонецЕсли;
КонецПроцедуры
