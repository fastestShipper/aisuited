"use strict";
// The complete catalog is registered before the desktop renders.
const langCodes = ["en","pt","de","zh","ru"];
let activeLang = "es";
const translations = Object.create(null);
function tr(message, ...values) {
  const text = translations[message]?.[langCodes.indexOf(activeLang)] ?? message;
  return text.replace(/\{(\d+)\}/g, (_, index) => values[index] ?? "");
}
// Un solo formato numérico en toda la ventana. Para el español, es-PE (1,234.5), el que
// ya usaba la tabla de manos y el mismo punto decimal de los niveles «0.5/1». Antes
// Resumen, reportes y sesiones usaban «es» (1234,5 y 12.345) en la misma pantalla.
// Se calcula en cada llamada para seguir el idioma aunque cambie tras la carga.
function numberLocale() { return activeLang==="es"?"es-PE":activeLang; }
const numberFormats=new Map();
function numberFormatter(options={}) {
  const key=numberLocale()+JSON.stringify(options);
  if(!numberFormats.has(key))numberFormats.set(key,new Intl.NumberFormat(numberLocale(),options));
  return numberFormats.get(key);
}
function defaultLocale() {
  for(const code of navigator.languages?.length?navigator.languages:[navigator.language]) {
    const lang=code?.split("-")[0]?.toLowerCase();
    if(lang==="es" || langCodes.includes(lang))return lang;
  }
  return "es";
}
const staticNodes=[],staticAttributes=[];
// Atributos con texto visible o leído por el lector de pantalla que se escriben a mano en index.html.
const translatedAttributes=["aria-label","placeholder","title"];
let documentTitle=null;
function collectInterfaceText() {
  const walker=document.createTreeWalker(document.body,NodeFilter.SHOW_TEXT);
  for(let node=walker.nextNode();node;node=walker.nextNode()){
    if(node.parentElement?.closest("script,style,option[lang]"))continue;
    const source=node.textContent.trim();
    if(translations[source])staticNodes.push([node,source,node.textContent.match(/^\s*/)[0],node.textContent.match(/\s*$/)[0]]);
  }
  for(const name of translatedAttributes)for(const item of document.querySelectorAll("["+name+"]")){
    const source=item.getAttribute(name);
    if(translations[source])staticAttributes.push([item,name,source]);
  }
  // aiSuited Lite cambia el título antes de cargar este archivo y conserva el suyo.
  if(translations[document.title])documentTitle=document.title;
}
function translateDocument() {
  for(const [node,source,before,after] of staticNodes)if(node.isConnected)node.textContent=before+tr(source)+after;
  for(const [item,name,source] of staticAttributes)if(item.isConnected)item.setAttribute(name,tr(source));
  if(documentTitle)document.title=tr(documentTitle);
}
function chooseLanguage(wanted) {
  activeLang=wanted==="es"||langCodes.includes(wanted)?wanted:defaultLocale();
  document.documentElement.lang=activeLang;
  const input=document.getElementById("locale");if(input)input.value=activeLang;
  translateDocument();
}
// Rows follow langCodes. Keep the Spanish key in the template so a new label is usable offline.
function addTranslations(rows) {
  for(const row of rows.trim().split("\n")) {
    const [key,...values]=row.split("|");
    if(values.length!==langCodes.length)throw new Error("Invalid translation: "+key);
    translations[key]=values;
  }
}
addTranslations(`
Navegación|Navigation|Navegação|Navigation|导航|Навигация
Resumen|Overview|Resumo|Übersicht|概览|Обзор
Mi resumen|My overview|Meu resumo|Meine Übersicht|我的概览|Мой обзор
Reportes|Reports|Relatórios|Berichte|报告|Отчёты
Sesiones|Sessions|Sessões|Sessions|牌局记录|Сессии
Manos|Hands|Mãos|Hände|手牌|Раздачи
Mano|Hand|Mão|Hand|手牌|Раздача
Resultado|Result|Resultado|Ergebnis|结果|Результат
Estado|Status|Estado|Status|状态|Статус
Cartas|Cards|Cartas|Karten|底牌|Карты
Modo|Mode|Modo|Modus|模式|Режим
Ayuda|Help|Ajuda|Hilfe|帮助|Справка
Idioma|Language|Idioma|Sprache|语言|Язык
Tracker local pospartida|Offline post-session tracker|Tracker local pós-sessão|Lokaler Tracker zur Nachanalyse|本地赛后追踪器|Локальный трекер для разбора после игры
Mis números|My stats|Minhas estatísticas|Meine Statistiken|我的统计|Мои показатели
Cargando biblioteca…|Loading library…|Carregando biblioteca…|Bibliothek wird geladen…|正在载入牌库…|Загрузка библиотеки…
Quitar filtros|Clear filters|Limpar filtros|Filter zurücksetzen|清除筛选|Сбросить фильтры
Reportes y filtros|Reports and filters|Relatórios e filtros|Berichte und Filter|报告和筛选|Отчёты и фильтры
Mis filtros|My filters|Meus filtros|Meine Filter|我的筛选|Мои фильтры
Crear filtro|Create filter|Criar filtro|Filter erstellen|创建筛选|Создать фильтр
Todo el historial|All history|Todo o histórico|Gesamter Verlauf|全部历史|Вся история
Período|Period|Período|Zeitraum|时间范围|Период
Período desde|Start date|Data inicial|Von|起始日期|С даты
Desde|From|De|Von|从|С
Hasta|To|Até|Bis|至|До
Agrupar por|Group by|Agrupar por|Gruppieren nach|分组依据|Группировать по
Modalidad|Game|Modalidade|Spielart|牌种|Дисциплина
Sala|Room|Sala|Pokerraum|扑克室|Покер-рум
Nivel|Stakes|Limite|Limit|级别|Лимит
Posición|Position|Posição|Position|位置|Позиция
Formato|Format|Formato|Format|赛制|Формат
Torneo|Tournament|Torneio|Turnier|锦标赛|Турнир
Unidad|Unit|Unidade|Einheit|单位|Единица
Jugadores|Players|Jogadores|Spieler|玩家|Игроки
Fichas|Chips|Fichas|Chips|筹码|Фишки
Anterior|Previous|Anterior|Zurück|上一个|Назад
Siguiente|Next|Próximo|Weiter|下一个|Далее
Cerrar|Close|Fechar|Schließen|关闭|Закрыть
Primeros pasos|Getting started|Primeiros passos|Erste Schritte|入门|Начало работы
Saltar tour|Skip tour|Pular guia|Tour überspringen|跳过导览|Пропустить
Repetir tour|Restart tour|Repetir guia|Tour wiederholen|重新导览|Повторить знакомство
Terminar|Finish|Concluir|Fertig|完成|Готово
Importar manos|Import hands|Importar mãos|Hände importieren|导入手牌|Импорт раздач
¿Dónde consigo mis manos?|Where do I find my hands?|Onde encontro minhas mãos?|Wo finde ich meine Hände?|在哪里找到我的牌谱？|Где найти мои раздачи?
Guía de estudio|Study guide|Guia de estudo|Lernmaterial|学习指南|Учебные материалы
O arrastra aquí tus historiales de sesiones terminadas.|Or drop histories from completed sessions here.|Ou arraste aqui históricos de sessões encerradas.|Oder ziehe Verläufe beendeter Sessions hierher.|或将已结束牌局的牌谱拖到此处。|Или перетащите сюда историю завершённых сессий.
Aún no hay manos importadas.|No hands imported yet.|Nenhuma mão importada ainda.|Noch keine Hände importiert.|尚未导入手牌。|Раздачи ещё не импортированы.
Pagué river y perdí|I called the river and lost|Paguei no river e perdi|River gecallt und verloren|河牌跟注并落败|Колл на ривере с проигрышем
Seguir revisando|Continue reviewing|Continuar revisão|Analyse fortsetzen|继续复盘|Продолжить разбор
Página anterior|Previous page|Página anterior|Vorherige Seite|上一页|Предыдущая страница
Página siguiente|Next page|Próxima página|Nächste Seite|下一页|Следующая страница
Reproducir selección|Replay selection|Reproduzir seleção|Auswahl abspielen|回放所选手牌|Воспроизвести выбранное
Sin manos que mostrar.|No hands to show.|Nenhuma mão para mostrar.|Keine Hände anzuzeigen.|没有可显示的手牌。|Раздач для показа нет.
Exportar selección CSV|Export selection as CSV|Exportar seleção CSV|Auswahl als CSV exportieren|导出所选项为 CSV|Экспорт выборки в CSV
Ninguna mano cargada. Importa manos o elige una en la tabla.|Import hands or choose a hand in the table to replay it.|Importe mãos ou escolha uma na tabela para reproduzir.|Importiere Hände oder wähle eine Hand aus der Tabelle.|请导入手牌或从表格选择一手进行回放。|Импортируйте раздачи или выберите раздачу в таблице для повтора.
Bote:|Pot:|Pote:|Pot:|底池：|Банк:
Mesa|Table|Mesa|Tisch|牌桌|Стол
Asientos|Seats|Assentos|Sitze|座位|Места
Controles del replayer|Replay controls|Controles do replayer|Wiedergabesteuerung|回放控制|Управление повтором
Acción|Action|Ação|Aktion|行动|Действие
Calle|Street|Rodada|Setzrunde|下注轮|Улица
Marcas|Bookmarks|Marcações|Markierungen|标记|Закладки
Acción anterior|Previous action|Ação anterior|Vorherige Aktion|上个行动|Предыдущее действие
Acción siguiente|Next action|Próxima ação|Nächste Aktion|下个行动|Следующее действие
Calle anterior|Previous street|Rodada anterior|Vorherige Setzrunde|上一轮|Предыдущая улица
Calle siguiente|Next street|Próxima rodada|Nächste Setzrunde|下一轮|Следующая улица
Mano anterior|Previous hand|Mão anterior|Vorherige Hand|上一手|Предыдущая раздача
Mano siguiente|Next hand|Próxima mão|Nächste Hand|下一手|Следующая раздача
Marcar acción|Bookmark action|Marcar ação|Aktion markieren|标记行动|Отметить действие
En el replayer|In replay|No replayer|In Wiedergabe|回放中|В повторе
Seleccionada|Selected|Selecionada|Ausgewählt|已选中|Выбрано
Sin manos para esta selección.|No hands match this selection.|Nenhuma mão nesta seleção.|Keine passenden Hände.|没有匹配的手牌。|По этой выборке нет раздач.
Saltar al replayer|Skip to replay|Ir ao replayer|Zur Wiedergabe springen|跳至回放|К повтору
Saltar a Sesiones|Skip to sessions|Ir às sessões|Zu Sessions springen|跳至牌局|К сессиям
Filtros de manos|Hand filters|Filtros de mãos|Handfilter|手牌筛选|Фильтры раздач
Paginación y selección de manos|Hand pages and selection|Paginação e seleção de mãos|Seiten und Handauswahl|手牌分页和选择|Страницы и выбор раздач
Pulsa «Importar manos» o arrastra tus archivos a la zona de arrastre.|Select Import hands or drop your files into the import area.|Escolha Importar mãos ou arraste arquivos para a área de importação.|Wähle Hände importieren oder ziehe Dateien in den Importbereich.|点击导入手牌，或将文件拖入导入区。|Выберите импорт раздач или перетащите файлы в область импорта.
Elige una mano de la lista; «Pagué river y perdí» acota la lista.|Pick a hand from the list. Use the river-call filter to narrow it down.|Escolha uma mão da lista. Use o filtro de call perdido no river.|Wähle eine Hand aus der Liste. Der River-Call-Filter grenzt die Auswahl ein.|从列表选择一手牌，可用河牌跟注落败筛选缩小范围。|Выберите раздачу из списка. Сузьте выборку фильтром колла на ривере.
Repasa la mano en el replayer por acción, calle o mano.|Step through actions, streets and hands in the replayer.|Avance por ação, rodada ou mão no replayer.|Gehe Aktionen, Setzrunden und Hände in der Wiedergabe durch.|在回放器中按行动、下注轮或手牌浏览。|Перемещайтесь по действиям, улицам и раздачам в повторе.
Marca una acción y retómala con «Seguir revisando».|Bookmark an action and return with Continue reviewing.|Marque uma ação e retome em Continuar revisão.|Markiere eine Aktion und öffne sie mit Analyse fortsetzen.|标记行动后点击继续复盘即可返回。|Отметьте действие и вернитесь к нему через Продолжить разбор.
Atajos con el foco en el replayer. Todos tienen botón equivalente bajo la mesa.|Keyboard shortcuts work when the replayer has focus. Buttons are below the table.|Atalhos funcionam com foco no replayer. Os botões ficam abaixo da mesa.|Tastenkürzel gelten in der Wiedergabe. Die Tasten findest du unter dem Tisch.|回放器获得焦点时可用快捷键。牌桌下方也有对应按钮。|Горячие клавиши работают в окне повтора. Кнопки расположены под столом.
Acción anterior / siguiente|Previous / next action|Ação anterior / seguinte|Vorherige / nächste Aktion|上个 / 下个行动|Предыдущее / следующее действие
Calle anterior / siguiente|Previous / next street|Rodada anterior / seguinte|Vorherige / nächste Setzrunde|上一轮 / 下一轮|Предыдущая / следующая улица
Mano anterior / siguiente|Previous / next hand|Mão anterior / seguinte|Vorherige / nächste Hand|上一手 / 下一手|Предыдущая / следующая раздача
Mayús|Shift|Shift|Umschalt|Shift|Shift
Re Pág|PgUp|PgUp|Bild ↑|PgUp|PgUp
Av Pág|PgDn|PgDn|Bild ↓|PgDn|PgDn
Biblioteca|Library|Biblioteca|Bibliothek|牌库|Библиотека
Carpetas de historiales|History folders|Pastas de históricos|Verlaufsordner|牌谱文件夹|Папки историй
Elige carpetas con sesiones terminadas. Al volver a abrir aiSuited se revisan los archivos nuevos.|Choose folders containing completed sessions. New files are checked when aiSuited opens.|Escolha pastas de sessões encerradas. Novos arquivos são verificados ao abrir o aiSuited.|Wähle Ordner mit beendeten Sessions. Neue Dateien werden beim Start geprüft.|请选择已结束牌局的文件夹。每次打开 aiSuited 时都会检查新文件。|Выберите папки завершённых сессий. Новые файлы проверяются при открытии aiSuited.
Añadir carpeta|Add folder|Adicionar pasta|Ordner hinzufügen|添加文件夹|Добавить папку
Actualizar carpetas|Refresh folders|Atualizar pastas|Ordner aktualisieren|刷新文件夹|Обновить папки
Copias de seguridad|Backups|Backups|Sicherungen|备份|Резервные копии
Guardar copia|Save backup|Salvar backup|Sicherung speichern|保存备份|Сохранить копию
Restaurar copia|Restore backup|Restaurar backup|Sicherung wiederherstellen|恢复备份|Восстановить копию
Torneos|Tournaments|Torneios|Turniere|锦标赛|Турниры
Ninguna carpeta elegida.|No folder selected.|Nenhuma pasta escolhida.|Kein Ordner ausgewählt.|尚未选择文件夹。|Папки не выбраны.
Aún no hay torneos importados.|No tournaments imported yet.|Nenhum torneio importado.|Noch keine Turniere importiert.|尚未导入锦标赛。|Турниры ещё не импортированы.
Inversión|Cost|Investimento|Einsatz|投入|Затраты
Cobrado|Payout|Recebido|Auszahlung|收入|Выплата
Puesto|Place|Posição final|Platz|名次|Место
Práctica con cuatro manos de ejemplo|Practice with four example hands|Prática com quatro mãos de exemplo|Übung mit vier Beispielhänden|四手示例牌练习|Практика на четырёх примерах
Practicar con cuatro manos de ejemplo|Practice with four example hands|Praticar com quatro mãos de exemplo|Mit vier Beispielhänden üben|用四手示例牌练习|Попробовать на четырёх примерах
Volver a mi biblioteca|Back to my library|Voltar à minha biblioteca|Zur eigenen Bibliothek|返回我的牌库|Вернуться в мою библиотеку
Ewald Mahr (Spewtard), jugador, profesor y desarrollador. Hice aiSuited por mi cuenta, con el feedback de mis alumnos y amigos.|Ewald Mahr (Spewtard), player, teacher and developer. I built aiSuited myself, with feedback from my students and friends.|Ewald Mahr (Spewtard), jogador, professor e desenvolvedor. Fiz o aiSuited por conta própria, com o feedback dos meus alunos e amigos.|Ewald Mahr (Spewtard), Spieler, Lehrer und Entwickler. Ich habe aiSuited selbst entwickelt, mit Feedback meiner Schüler und Freunde.|我是 Ewald Mahr（Spewtard），一名玩家、教师和开发者。我独立开发了 aiSuited，并听取了学生和朋友的反馈。|Эвальд Мар (Spewtard), игрок, преподаватель и разработчик. Я сам создал aiSuited с учётом отзывов учеников и друзей.
`);
addTranslations(`
Sin dato|Unknown|Sem dado|Unbekannt|无数据|Нет данных
Muestra|Sample|Amostra|Stichprobe|样本|Выборка
Muestra pequeña|Small sample|Amostra pequena|Kleine Stichprobe|样本较小|Малая выборка
Casos|Cases|Casos|Treffer|符合次数|Случаи
Oportunidades|Opportunities|Oportunidades|Gelegenheiten|机会|Возможности
Definición|Definition|Definição|Definition|定义|Определение
{0} casos|{0} cases|{0} casos|{0} Treffer|{0} 次符合|Случаи: {0}
{0} oportunidades|{0} opportunities|{0} oportunidades|{0} Gelegenheiten|{0} 次机会|Возможности: {0}
{0} casos de {1} oportunidades|{0} cases in {1} opportunities|{0} casos em {1} oportunidades|{0} Treffer bei {1} Gelegenheiten|{1} 次机会中符合 {0} 次|{0} из {1} возможностей
1 mano en la selección|1 hand in selection|1 mão na seleção|1 Hand in der Auswahl|所选手牌数：1|В выборке 1 раздача
{0} manos en la selección|{0} hands in selection|{0} mãos na seleção|{0} Hände in der Auswahl|所选手牌数：{0}|Раздач в выборке: {0}
{0} manos antiguas tienen datos parciales. Reimporta los historiales para completar los reportes.|{0} older hands have partial data. Reimport the histories to complete the reports.|{0} mãos antigas têm dados parciais. Reimporte os históricos para completar os relatórios.|Bei {0} älteren Händen fehlen Daten. Importiere die Verläufe erneut, um die Berichte zu vervollständigen.|{0} 手旧牌的数据不完整。请重新导入牌谱以完善报告。|У {0} старых раздач неполные данные. Для полных отчётов импортируйте истории повторно.
Recalculando las estadísticas con las definiciones actuales: {0} de {1} manos. Puedes seguir usando aiSuited.|Recalculating your statistics with the current definitions: {0} of {1} hands. You can keep using aiSuited.|Recalculando as estatísticas com as definições atuais: {0} de {1} mãos. Você pode continuar usando o aiSuited.|Statistiken werden mit den aktuellen Definitionen neu berechnet: {0} von {1} Händen. Du kannst aiSuited weiter nutzen.|正在按当前定义重新计算统计：{0} / {1} 手。你可以继续使用 aiSuited。|Пересчёт статистики по текущим определениям: {0} из {1} раздач. aiSuited можно продолжать использовать.
Preparando los filtros de stack y bote: {0} de {1} manos. Puedes seguir usando aiSuited.|Preparing the stack and pot filters: {0} of {1} hands. You can keep using aiSuited.|Preparando os filtros de stack e pote: {0} de {1} mãos. Você pode continuar usando o aiSuited.|Die Filter für Stack und Pot werden vorbereitet: {0} von {1} Händen. Du kannst aiSuited weiter nutzen.|正在准备筹码和底池筛选：{0} / {1} 手。你可以继续使用 aiSuited。|Подготовка фильтров по стеку и банку: {0} из {1} раздач. aiSuited можно продолжать использовать.
Estadísticas recalculadas: {0} manos actualizadas.|Statistics recalculated: {0} hands updated.|Estatísticas recalculadas: {0} mãos atualizadas.|Statistiken neu berechnet: {0} Hände aktualisiert.|统计已重新计算：更新了 {0} 手。|Статистика пересчитана, обновлено раздач: {0}.
Estadísticas al día con las definiciones actuales.|Statistics are up to date with the current definitions.|Estatísticas em dia com as definições atuais.|Die Statistiken entsprechen den aktuellen Definitionen.|统计已与当前定义保持一致。|Статистика соответствует текущим определениям.
{0} manos conservan el cálculo anterior de sus estadísticas: la biblioteca no guarda todo lo necesario para recalcularlas. Reimporta sus historiales para actualizarlas.|{0} hands keep their previous statistics: the library does not store everything needed to recalculate them. Reimport their histories to update them.|{0} mãos mantêm o cálculo anterior das estatísticas: a biblioteca não guarda tudo o que é preciso para recalculá-las. Reimporte os históricos para atualizá-las.|{0} Hände behalten ihre bisherigen Statistiken: Die Bibliothek speichert nicht alles, was für die Neuberechnung nötig ist. Importiere ihre Verläufe erneut, um sie zu aktualisieren.|{0} 手保留之前的统计：牌库没有保存重新计算所需的全部数据。请重新导入这些牌谱以更新。|У {0} раздач осталась прежняя статистика: в библиотеке нет всех данных для пересчёта. Импортируйте их истории повторно, чтобы обновить.
El recálculo de las estadísticas sigue pendiente. Continuará al volver a abrir la biblioteca.|The statistics recalculation is still pending. It will continue the next time the library opens.|O recálculo das estatísticas continua pendente. Ele seguirá quando a biblioteca for aberta de novo.|Die Neuberechnung der Statistiken steht noch aus. Sie wird beim nächsten Öffnen der Bibliothek fortgesetzt.|统计重新计算尚未完成，下次打开牌库时会继续。|Пересчёт статистики ещё не завершён. Он продолжится при следующем открытии библиотеки.
No se pudo cargar el reporte.|Could not load the report.|Não foi possível carregar o relatório.|Bericht konnte nicht geladen werden.|无法加载报告。|Не удалось загрузить отчёт.
Reintentar|Retry|Tentar novamente|Erneut versuchen|重试|Повторить
El final del período debe ser posterior al inicio.|The end date must follow the start date.|A data final deve ser posterior à inicial.|Das Enddatum muss nach dem Startdatum liegen.|结束日期必须晚于开始日期。|Конечная дата должна следовать за начальной.
Cualquiera|Any|Qualquer|Beliebig|任意|Любой
Gané|I won|Ganhei|Gewonnen|我赢了|Выигрыш
Perdí|I lost|Perdi|Verloren|我输了|Проигрыш
Quedé a cero|Broke even|Empatei|Ausgeglichen|持平|В ноль
Estadística|Statistic|Estatística|Statistik|统计项|Показатель
ID de torneo|Tournament ID|ID do torneio|Turnier-ID|锦标赛 ID|ID турнира
Manos iniciales (AA, KK, AKs…)|Starting hands (AA, KK, AKs…)|Mãos iniciais (AA, KK, AKs…)|Starthände (AA, KK, AKs…)|起手牌（AA、KK、AKs…）|Стартовые руки (AA, KK, AKs…)
Mi secuencia de acciones|My action sequence|Minha sequência de ações|Meine Aktionsfolge|我的行动序列|Моя последовательность действий
Combinar filtros|Combine filters|Combinar filtros|Filter kombinieren|组合筛选|Комбинировать фильтры
Todos|All of|Todos|Alle|全部|Все
Cualquiera de|Any of|Qualquer um|Eines davon|任一|Любое из
Excluir|Exclude|Excluir|Ausschließen|排除|Исключить
Condición|Condition|Condição|Bedingung|条件|Условие
Filtro|Filter|Filtro|Filter|筛选|Фильтр
Añadir condición|Add condition|Adicionar condição|Bedingung ergänzen|添加条件|Добавить условие
Quitar|Remove|Remover|Entfernen|移除|Убрать
Crear estadística|Create statistic|Criar estatística|Statistik erstellen|创建统计项|Создать показатель
Nombre|Name|Nome|Name|名称|Название
Descripción|Description|Descrição|Beschreibung|说明|Описание
Autor|Author|Autor|Autor|作者|Автор
¿Cuándo hubo oportunidad?|When was there an opportunity?|Quando houve oportunidade?|Wann gab es eine Gelegenheit?|何时存在机会？|Когда была возможность?
¿Qué ocurrió?|What happened?|O que aconteceu?|Was ist passiert?|发生了什么？|Что произошло?
Manos que cumplen|Matching hands|Mãos correspondentes|Passende Hände|匹配的手牌|Подходящие раздачи
Calculando muestra…|Calculating sample…|Calculando amostra…|Stichprobe wird berechnet…|正在计算样本…|Расчёт выборки…
Ver manos|View hands|Ver mãos|Hände anzeigen|查看手牌|Показать раздачи
Guardar|Save|Salvar|Speichern|保存|Сохранить
Buscar estadística|Find statistic|Buscar estatística|Statistik suchen|查找统计项|Найти показатель
Restaurar selección inicial|Restore default selection|Restaurar seleção inicial|Standardauswahl wiederherstellen|恢复默认选择|Восстановить исходный выбор
Subir {0}|Move {0} up|Mover {0} para cima|{0} nach oben|上移 {0}|Поднять {0}
Bajar {0}|Move {0} down|Mover {0} para baixo|{0} nach unten|下移 {0}|Опустить {0}
Mis filtros y estadísticas|My filters and stats|Meus filtros e estatísticas|Meine Filter und Statistiken|我的筛选和统计|Мои фильтры и показатели
Importar regla|Import rule|Importar regra|Regel importieren|导入规则|Импорт правила
Filtros oficiales|Official filters|Filtros oficiais|Offizielle Filter|官方筛选|Официальные фильтры
Aplicar|Apply|Aplicar|Anwenden|应用|Применить
Crear variante|Make a copy|Criar variante|Variante erstellen|创建变体|Создать вариант
Usar plantilla de defensa de BB|Use BB defence template|Usar modelo de defesa do BB|BB-Defence-Vorlage verwenden|使用大盲防守模板|Использовать шаблон защиты BB
Mi call de BB frente a BTN|My BB call against BTN|Meu call no BB contra BTN|Mein BB-Call gegen BTN|我的大盲对按钮位跟注|Мой колл на BB против BTN
Pagué un steal de BTN desde BB|I called a BTN steal from BB|Paguei no BB um steal do BTN|BTN-Steal im BB gecallt|我在大盲跟注按钮位偷盲|Колл стила BTN с BB
Mi colección|My collection|Minha coleção|Meine Sammlung|我的收藏|Моя коллекция
Aún no has guardado reglas.|No saved rules yet.|Você ainda não salvou regras.|Noch keine Regeln gespeichert.|尚未保存规则。|Сохранённых правил пока нет.
Compartir|Share|Compartilhar|Teilen|分享|Поделиться
Compartir regla|Share rule|Compartilhar regra|Regel teilen|分享规则|Поделиться правилом
Copia esta definición para compartirla|Copy this definition to share it|Copie a definição para compartilhar|Definition zum Teilen kopieren|复制此定义进行分享|Скопируйте определение, чтобы поделиться
Pega la definición de aiSuited|Paste the aiSuited definition|Cole a definição do aiSuited|aiSuited-Definition einfügen|粘贴 aiSuited 定义|Вставьте определение aiSuited
Instalar regla|Install rule|Instalar regra|Regel installieren|安装规则|Установить правило
Definición de regla inválida.|Invalid rule definition.|Definição de regra inválida.|Ungültige Regeldefinition.|规则定义无效。|Некорректное определение правила.
Condiciones no admitidas.|Unsupported conditions.|Condições não suportadas.|Nicht unterstützte Bedingungen.|不支持的条件。|Условия не поддерживаются.
El evento debe acotar las oportunidades.|The event must narrow the opportunities.|O evento deve restringir as oportunidades.|Das Ereignis muss die Gelegenheiten eingrenzen.|事件必须限定机会范围。|Событие должно сужать выборку возможностей.
La colección está llena.|The collection is full.|A coleção está cheia.|Die Sammlung ist voll.|收藏已满。|Коллекция заполнена.
No se pudo calcular.|Could not calculate.|Não foi possível calcular.|Berechnung fehlgeschlagen.|无法计算。|Расчёт не удался.
{0} manos exportadas.|{0} hands exported.|{0} mãos exportadas.|{0} Hände exportiert.|已导出 {0} 手牌。|Экспортировано раздач: {0}.
No se pudo exportar la selección.|Could not export the selection.|Não foi possível exportar a seleção.|Auswahl konnte nicht exportiert werden.|无法导出所选项。|Не удалось экспортировать выборку.
No se pudieron guardar las preferencias.|Could not save preferences.|Não foi possível salvar as preferências.|Einstellungen konnten nicht gespeichert werden.|无法保存偏好设置。|Не удалось сохранить настройки.
No se pudieron cargar las preferencias.|Could not load preferences.|Não foi possível carregar as preferências.|Einstellungen konnten nicht geladen werden.|无法加载偏好设置。|Не удалось загрузить настройки.
Procesando…|Working…|Processando…|In Bearbeitung…|处理中…|Выполняется…
No se pudo completar la operación.|Could not complete the operation.|Não foi possível concluir a operação.|Vorgang konnte nicht abgeschlossen werden.|无法完成操作。|Не удалось завершить операцию.
No se pudieron actualizar las carpetas de historiales.|Could not refresh history folders.|Não foi possível atualizar as pastas de históricos.|Verlaufsordner konnten nicht aktualisiert werden.|无法刷新牌谱文件夹。|Не удалось обновить папки историй.
No se pudo cambiar de biblioteca.|Could not switch library.|Não foi possível trocar de biblioteca.|Bibliothek konnte nicht gewechselt werden.|无法切换牌库。|Не удалось переключить библиотеку.
¿Elegir una copia para reemplazar la biblioteca abierta?|Choose a backup to replace the open library?|Escolher um backup para substituir a biblioteca aberta?|Sicherung auswählen und die aktuelle Bibliothek ersetzen?|选择备份以替换当前牌库？|Выбрать копию для замены открытой библиотеки?
Copia guardada · {0} manos · {1}|Backup saved · {0} hands · {1}|Backup salvo · {0} mãos · {1}|Sicherung gespeichert · {0} Hände · {1}|备份已保存 · {0} 手牌 · {1}|Копия сохранена · раздач: {0} · {1}
Importadas: {0} · Duplicadas: {1} · Omitidas: {2}|Imported: {0} · Duplicates: {1} · Skipped: {2}|Importadas: {0} · Duplicadas: {1} · Ignoradas: {2}|Importiert: {0} · Duplikate: {1} · Übersprungen: {2}|已导入：{0} · 重复：{1} · 跳过：{2}|Импортировано: {0} · Дубликатов: {1} · Пропущено: {2}
Resúmenes de torneo: {0}|Tournament summaries: {0}|Resumos de torneio: {0}|Turnierzusammenfassungen: {0}|锦标赛总结：{0}|Итоги турниров: {0}
Hora corregida: {0}|Time corrected: {0}|Horário corrigido: {0}|Uhrzeit korrigiert: {0}|已修正时间：{0}|Время исправлено: {0}
Entendido|Got it|Entendi|Verstanden|知道了|Понятно
aiSuited muestra ahora las fechas y horas en la hora de este equipo.|aiSuited now shows dates and times in this computer's time zone.|O aiSuited agora mostra datas e horários no fuso horário deste computador.|aiSuited zeigt Datum und Uhrzeit jetzt in der Zeitzone dieses Computers an.|aiSuited 现在按本机时区显示日期和时间。|Теперь aiSuited показывает даты и время в часовом поясе этого компьютера.
Se corrigió sola la hora de {0} manos de iPoker.|The time of {0} iPoker hands was corrected automatically.|O horário de {0} mãos do iPoker foi corrigido automaticamente.|Die Uhrzeit von {0} iPoker-Händen wurde automatisch korrigiert.|已自动修正 {0} 手 iPoker 牌的时间。|Время {0} раздач iPoker исправлено автоматически.
Si importaste historiales de GGPoker con el nombre del archivo cambiado, vuelve a importarlos para corregir su hora.|If you imported GGPoker histories from renamed files, import them again to correct their time.|Se você importou históricos do GGPoker com o nome do arquivo alterado, importe-os de novo para corrigir o horário.|Wenn du GGPoker-Verläufe aus umbenannten Dateien importiert hast, importiere sie erneut, um ihre Uhrzeit zu korrigieren.|如果你导入过改了文件名的 GGPoker 牌谱，请重新导入以修正时间。|Если вы импортировали истории GGPoker из переименованных файлов, импортируйте их снова, чтобы исправить время.
 o | or | ou | oder | 或 | или 
 y | and | e | und | 且 | и 
De tu carpeta de personalización|From your customization folder|Da sua pasta de personalização|Aus deinem Anpassungsordner|来自你的个性化文件夹|Из вашей папки настроек
{0} manos elegidas|{0} selected hands|{0} mãos selecionadas|{0} ausgewählte Hände|已选择 {0} 手牌|Выбрано раздач: {0}
El nombre de perfil debe tener entre 1 y 70 caracteres.|The profile name must be 1 to 70 characters long.|O nome do perfil deve ter entre 1 e 70 caracteres.|Der Profilname muss 1 bis 70 Zeichen lang sein.|档案名称须为 1 到 70 个字符。|Имя профиля должно содержать от 1 до 70 символов.
Ya existe un perfil con ese nombre.|A profile with that name already exists.|Já existe um perfil com esse nome.|Ein Profil mit diesem Namen existiert bereits.|已存在同名档案。|Профиль с таким именем уже существует.
Vuelve a tu biblioteca para realizar esta operación.|Return to your library to do this.|Volte à sua biblioteca para realizar esta operação.|Kehre zu deiner Bibliothek zurück, um dies zu tun.|请返回你的牌库再执行此操作。|Вернитесь в свою библиотеку, чтобы выполнить это действие.
Manos {0}–{1}|Hands {0}–{1}|Mãos {0}–{1}|Hände {0}–{1}|手牌 {0}–{1}|Раздачи {0}–{1}
{0} fichas|{0} chips|{0} fichas|{0} Chips|{0} 筹码|{0} фишек
Resultado: {0} fichas|Result: {0} chips|Resultado: {0} fichas|Ergebnis: {0} Chips|结果：{0} 筹码|Результат: {0} фишек
Inicial: {0} fichas|Start: {0} chips|Inicial: {0} fichas|Start: {0} Chips|初始：{0} 筹码|Начало: {0} фишек
Acción {0} de {1}|Action {0} of {1}|Ação {0} de {1}|Aktion {0} von {1}|行动 {0}/{1}|Действие {0} из {1}
Paso {0} de {1}|Step {0} of {1}|Passo {0} de {1}|Schritt {0} von {1}|步骤 {0}/{1}|Шаг {0} из {1}
{0} de {1}|{0} of {1}|{0} de {1}|{0} {1}|{1}{0}|{0} {1}
picas|spades|espadas|Pik|黑桃|пики
tréboles|clubs|paus|Kreuz|梅花|трефы
diamantes|diamonds|ouros|Karo|方块|бубны
corazones|hearts|copas|Herz|红桃|червы
En reparto|Being dealt|Em distribuição|Wird ausgeteilt|发牌中|Сдача карт
Se retira|Folds|Desiste|Fold|弃牌|Фолд
Iguala|Calls|Paga|Call|跟注|Колл
Sube|Raises|Aumenta|Raise|加注|Рейз
Pasa|Checks|Dá check|Check|过牌|Чек
Apuesta|Bets|Aposta|Bet|下注|Ставка
Pone el ante|Posts ante|Põe o ante|Setzt Ante|下前注|Ставит анте
Pone la ciega pequeña|Posts small blind|Põe o small blind|Setzt Small Blind|下小盲|Ставит малый блайнд
Pone la ciega grande|Posts big blind|Põe o big blind|Setzt Big Blind|下大盲|Ставит большой блайнд
Pone la ciega del botón|Posts button blind|Põe o blind do botão|Setzt Button Blind|下按钮盲|Ставит блайнд баттона
Pone el ante vivo|Posts live ante|Põe o ante vivo|Setzt Live Ante|下活前注|Ставит живое анте
Pone el straddle|Posts straddle|Põe o straddle|Setzt Straddle|下抓头注|Ставит страддл
Pone fichas|Posts chips|Põe fichas|Setzt Chips|投放筹码|Ставит фишки
Conciliado|Reconciled|Conciliado|Abgeglichen|已核对|Сверено
Premio no monetario|Non-cash prize|Prêmio não monetário|Sachpreis|非现金奖励|Неденежный приз
Falta el resumen de la sala|Room summary missing|Falta o resumo da sala|Raumzusammenfassung fehlt|缺少牌室摘要|Нет сводки рума
La mano abierta está fuera de la página visible.|The open hand is outside this page.|A mão aberta está fora da página atual.|Die geöffnete Hand liegt außerhalb dieser Seite.|打开的手牌不在此页。|Открытая раздача на другой странице.
No se pudo cargar la lista de manos.|Could not load the hand list.|Não foi possível carregar as mãos.|Handliste konnte nicht geladen werden.|无法加载手牌列表。|Не удалось загрузить список раздач.
No se pudo abrir esta mano.|Could not open this hand.|Não foi possível abrir esta mão.|Hand konnte nicht geöffnet werden.|无法打开此手牌。|Не удалось открыть раздачу.
Acción marcada.|Action bookmarked.|Ação marcada.|Aktion markiert.|行动已标记。|Действие отмечено.
No se pudo guardar la marca.|Could not save bookmark.|Não foi possível salvar a marca.|Markierung konnte nicht gespeichert werden.|无法保存标记。|Не удалось сохранить закладку.
La mano marcada está fuera de la página visible.|The bookmarked hand is outside this page.|A mão marcada está fora da página atual.|Markierte Hand liegt außerhalb dieser Seite.|标记的手牌不在此页。|Отмеченная раздача на другой странице.
No se pudo consultar la última marca.|Could not load the last bookmark.|Não foi possível consultar a última marca.|Letzte Markierung konnte nicht geladen werden.|无法加载上次标记。|Не удалось загрузить последнюю закладку.
No se pudo importar la sesión.|Could not import session.|Não foi possível importar a sessão.|Session konnte nicht importiert werden.|无法导入牌局。|Не удалось импортировать сессию.
Selecciona tus historiales en el explorador de archivos.|Choose your histories in the file picker.|Escolha seus históricos no seletor de arquivos.|Wähle Verläufe im Dateidialog aus.|请在文件选择器中选择牌谱。|Выберите истории в диалоге файлов.
Abre aiSuited de escritorio para importar y revisar historiales.|Open the desktop app to import and review hands.|Abra o aplicativo de desktop para importar e revisar mãos.|Öffne die Desktop-App, um Hände zu importieren und zu analysieren.|请打开桌面应用导入并复盘牌谱。|Откройте приложение для импорта и разбора раздач.
La biblioteca pertenece a otro jugador. Selecciona solo historiales del jugador de esta biblioteca.|This library belongs to another player. Select histories for its player.|Esta biblioteca pertence a outro jogador. Escolha históricos do jogador desta biblioteca.|Diese Bibliothek gehört einem anderen Spieler. Wähle passende Verläufe.|此牌库属于另一位玩家。请选择该牌库玩家的牌谱。|Библиотека принадлежит другому игроку. Выберите истории владельца библиотеки.
`);
activeLang=defaultLocale();
try{
  const id=sessionStorage.getItem("aiSuited.profileId");
  const key=(id && /^[1-9]\d*$/.test(id)?"perfil."+id+".":"")+"aiSuited.tracker.preferences.v1";
  const local=JSON.parse(localStorage.getItem(key));
  if(local?.lang==="es" || langCodes.includes(local?.lang))activeLang=local.lang;
}catch{}

addTranslations(`
Mes|Month|Mês|Monat|月份|Месяц
Sin showdown (bb)|Non-showdown (bb)|Sem showdown (bb)|Ohne Showdown (BB)|非摊牌（bb）|Без вскрытия (BB)
Ajustar|Adjust|Ajustar|Anpassen|调整|Уточнить
Completar importes del torneo|Complete tournament amounts|Completar valores do torneio|Turnierbeträge ergänzen|补充锦标赛金额|Дополнить суммы турнира
Al guardar la primera copia se recuerda su destino para copias automáticas.|Saving the first backup sets the destination for automatic backups.|Salvar o primeiro backup define o destino dos backups automáticos.|Die erste Sicherung legt das Ziel der automatischen Sicherungen fest.|首次保存备份时会记住自动备份位置。|При первом сохранении выбирается папка автоматических копий.
Última copia · {0}|Last backup · {0}|Último backup · {0}|Letzte Sicherung · {0}|上次备份 · {0}|Последняя копия · {0}
El resumen discrepa del ajuste manual|Summary differs from manual entry|Resumo diverge do ajuste manual|Zusammenfassung weicht von manueller Eingabe ab|摘要与手动修正不一致|Сводка расходится с ручной корректировкой
Moneda sin documentar|Currency unknown|Moeda desconhecida|Währung unbekannt|币种未知|Валюта не указана
Inversión sin documentar|Cost unknown|Investimento desconhecido|Kosten unbekannt|投入未知|Затраты не указаны
Premio sin documentar|Payout unknown|Prêmio desconhecido|Auszahlung unbekannt|奖励未知|Выплата не указана
Puesto pendiente|Place pending|Posição final pendente|Platz ausstehend|名次待定|Место не указано
Entrada gratuita|Free entry|Entrada gratuita|Kostenlose Teilnahme|免费参赛|Бесплатный вход
Completado manualmente|Completed manually|Concluído manualmente|Manuell ergänzt|手动补充|Заполнено вручную
La sala añade fichas al bote|The room adds chips to the pot|A sala adiciona fichas ao pote|Der Anbieter legt Chips in den Pot|牌室向底池添加筹码|Рум добавляет фишки в банк
Se reparten cartas comunitarias|Community cards dealt|Cartas comunitárias distribuídas|Gemeinschaftskarten ausgeteilt|发出公共牌|Выложены общие карты
Recupera la apuesta no igualada|Uncalled bet returned|Aposta não paga devolvida|Nicht bezahlte Bet zurück|退回未跟注的下注|Непринятая ставка возвращена
Cobra del bote|Collects from pot|Recebe do pote|Erhält aus dem Pot|赢得底池筹码|Получает из банка
Decisiones marcadas|Bookmarked decisions|Decisões marcadas|Markierte Entscheidungen|已标记的决策|Отмеченные решения
Etiqueta y nota|Tag and note|Etiqueta e nota|Label und Notiz|标签和笔记|Метка и заметка
`);

addTranslations(`
Apariencia|Appearance|Aparência|Darstellung|外观|Оформление
Paleta inválida.|Invalid palette.|Paleta inválida.|Ungültige Palette.|无效配色。|Некорректная палитра.
Usa colores hexadecimales de seis cifras.|Use six-digit hexadecimal colors.|Use cores hexadecimais de seis dígitos.|Verwende sechsstellige Hex-Farben.|请使用六位十六进制颜色。|Используйте шестизначные HEX-цвета.
Oficiales|Official|Oficiais|Offiziell|官方|Официальные
Mis temas|My themes|Meus temas|Meine Designs|我的主题|Мои темы
Crear tema|Create theme|Criar tema|Design erstellen|创建主题|Создать тему
Importar paleta|Import palette|Importar paleta|Palette importieren|导入配色|Импорт палитры
Versión|Version|Versão|Version|版本|Версия
Licencia|License|Licença|Lizenz|许可证|Лицензия
Fondo|Background|Fundo|Hintergrund|背景|Фон
Texto|Text|Texto|Text|文字|Текст
Acento|Accent|Destaque|Akzent|强调色|Акцент
Guardar y aplicar|Save and apply|Salvar e aplicar|Speichern und anwenden|保存并应用|Сохранить и применить
Compartir paleta|Share palette|Compartilhar paleta|Palette teilen|分享配色|Поделиться палитрой
Pega la paleta JSON o colors.toml|Paste palette JSON or colors.toml|Cole o JSON da paleta ou colors.toml|Paletten-JSON oder colors.toml einfügen|粘贴配色 JSON 或 colors.toml|Вставьте JSON палитры или colors.toml
Elegir archivo de paleta|Choose palette file|Escolher arquivo da paleta|Palettendatei wählen|选择配色文件|Выбрать файл палитры
Vista previa|Preview|Pré-visualizar|Vorschau|预览|Предпросмотр
Regular · Cristal|Regular · Glass|Regular · Vidro|Regular · Glas|常规 · 玻璃|Обычная · Стекло
Modo ligero|Lite mode|Modo leve|Leichter Modus|轻量模式|Облегчённый режим
Interfaz Ultra Light: blanco y negro, sin transparencias ni animaciones, para computadoras con pocos recursos.|Ultra Light interface: black and white, no transparency and no animations, for low-spec computers.|Interface Ultra Light: preto e branco, sem transparências nem animações, para computadores com poucos recursos.|Ultra-Light-Oberfläche: schwarz-weiß, ohne Transparenz und Animationen, für leistungsschwache Computer.|Ultra Light 界面：黑白、无透明效果、无动画，适合配置较低的电脑。|Интерфейс Ultra Light: чёрно-белый, без прозрачности и анимаций, для слабых компьютеров.
Lee las mismas manos y calcula las mismas stats que aiSuited. El tema Cristal y las paletas están en aiSuited, que se instala aparte.|Reads the same hands and calculates the same stats as aiSuited. The Glass theme and palettes are in aiSuited, which installs separately.|Lê as mesmas mãos e calcula as mesmas stats que o aiSuited. O tema Vidro e as paletas estão no aiSuited, que se instala à parte.|Liest dieselben Hände und berechnet dieselben Stats wie aiSuited. Das Glas-Design und die Paletten gibt es in aiSuited, das separat installiert wird.|读取相同的手牌并计算相同的数据，与 aiSuited 一致。玻璃主题和配色在 aiSuited 中，需单独安装。|Читает те же раздачи и считает ту же статистику, что и aiSuited. Тема «Стекло» и палитры есть в aiSuited, который устанавливается отдельно.
Sin desenfoque ni movimiento. En equipos lentos, el cristal se apaga solo.|No blur and no motion. On slow computers the glass turns itself off.|Sem desfoque nem movimento. Em computadores lentos, o vidro se desliga sozinho.|Ohne Unschärfe und Bewegung. Auf langsamen Rechnern schaltet sich das Glas von selbst ab.|无模糊、无动效。电脑较慢时，玻璃效果会自动关闭。|Без размытия и анимации. На медленных компьютерах стекло отключается само.
Incluye {0} colores de Omarchy para estados y gráficos.|Includes {0} Omarchy colors for states and charts.|Inclui {0} cores do Omarchy para estados e gráficos.|Enthält {0} Omarchy-Farben für Zustände und Diagramme.|包含 {0} 种 Omarchy 颜色，用于状态和图表。|Включает {0} цветов Omarchy для состояний и графиков.
`);
addTranslations(`
Las condiciones se contradicen.|The conditions conflict.|As condições se contradizem.|Die Bedingungen widersprechen sich.|条件互相矛盾。|Условия противоречат друг другу.
Curva de resultados|Results graph|Curva de resultados|Ergebniskurve|成绩曲线|График результатов
Detalles de importación|Import details|Detalhes da importação|Importdetails|导入详情|Подробности импорта
Otros archivos|Other files|Outros arquivos|Weitere Dateien|其他文件|Другие файлы
Ejemplo: {0}|Example: {0}|Exemplo: {0}|Beispiel: {0}|示例：{0}|Пример: {0}
Manos con una línea que aiSuited no sabe leer, como un «cashed out»: {0}. Se conservan, pero su resultado puede no incluir ese dinero.|Hands with a line aiSuited can't read, such as a "cashed out": {0}. They are kept, but their result may not include that money.|Mãos com uma linha que o aiSuited não sabe ler, como um "cashed out": {0}. Elas são mantidas, mas o resultado pode não incluir esse dinheiro.|Hände mit einer Zeile, die aiSuited nicht lesen kann, etwa ein „cashed out“: {0}. Sie bleiben erhalten, aber ihr Ergebnis enthält dieses Geld eventuell nicht.|含有 aiSuited 无法读取的行（例如“cashed out”）的牌局：{0}。这些牌局会保留，但结果可能不包含这笔钱。|Раздачи со строкой, которую aiSuited не умеет читать, например «cashed out»: {0}. Они сохраняются, но их результат может не учитывать эти деньги.
Manos que no dicen la ciega grande del nivel: {0}. Se tomó lo que se pagó; se conservan, pero su resultado en bb y el bb/100 pueden salir inflados.|Hands that don't state the level's big blind: {0}. The amount paid was used; they are kept, but their result in bb and the bb/100 may come out inflated.|Mãos que não informam o big blind do nível: {0}. Foi usado o valor pago; elas são mantidas, mas o resultado em bb e o bb/100 podem sair inflados.|Hände ohne Angabe des Big Blinds der Stufe: {0}. Es wurde der gezahlte Betrag genommen; sie bleiben erhalten, aber ihr Ergebnis in bb und die bb/100 können zu hoch ausfallen.|未写明本级别大盲注的牌局：{0}。已按实际支付金额计算；这些牌局会保留，但以 bb 计的结果和 bb/100 可能偏高。|Раздачи без большого блайнда уровня: {0}. Взята уплаченная сумма; раздачи сохраняются, но их результат в bb и bb/100 может быть завышен.
La copia elegida reemplazará la biblioteca abierta de este perfil.|The selected backup will replace this profile’s open library.|A cópia escolhida substituirá a biblioteca aberta deste perfil.|Die gewählte Sicherung ersetzt die offene Bibliothek dieses Profils.|所选备份将替换此档案当前打开的牌库。|Выбранная копия заменит открытую библиотеку этого профиля.
Elegir copia|Choose backup|Escolher backup|Sicherung wählen|选择备份|Выбрать копию
Cancelar|Cancel|Cancelar|Abbrechen|取消|Отмена
`);
// Composición de escritorio: barra lateral, Resumen con resultados y vistas propias.
addTranslations(`
Saltar al contenido|Skip to content|Ir para o conteúdo|Zum Inhalt springen|跳至内容|К содержимому
Estadísticas|Statistics|Estatísticas|Statistiken|统计|Статистика
Biblioteca local|Local library|Biblioteca local|Lokale Bibliothek|本地牌库|Локальная библиотека
Práctica|Practice|Prática|Übung|练习|Практика
Selección|Selection|Seleção|Auswahl|当前选择|Выборка
Resultado neto|Net result|Resultado líquido|Nettoergebnis|净结果|Чистый результат
Evolución del resultado|Result over time|Evolução do resultado|Ergebnisverlauf|成绩走势|Динамика результата
Resultados de|Results for|Resultados de|Ergebnisse für|结果范围|Результаты для
Explorar tramo|Explore a range|Explorar período|Zeitraum erkunden|查看区间|Изучить период
Importa tu primera sesión|Import your first session|Importe sua primeira sessão|Importiere deine erste Session|导入你的第一场牌局|Импортируйте первую сессию
Elige los historiales de tus sesiones terminadas. Todo se analiza en este equipo.|Choose the histories of your finished sessions. Everything is analysed on this computer.|Escolha os históricos das suas sessões encerradas. Tudo é analisado neste computador.|Wähle die Verläufe deiner beendeten Sessions. Alles wird auf diesem Computer ausgewertet.|选择已结束牌局的牌谱。所有分析都在这台电脑上完成。|Выберите истории завершённых сессий. Весь анализ выполняется на этом компьютере.
Ver estadísticas|View statistics|Ver estatísticas|Statistiken anzeigen|查看统计|Открыть статистику
Tus frecuencias aparecerán aquí al importar manos.|Your frequencies will appear here once you import hands.|Suas frequências aparecerão aqui ao importar mãos.|Deine Häufigkeiten erscheinen hier nach dem Import.|导入手牌后，这里会显示你的频率。|Ваши частоты появятся здесь после импорта раздач.
Elige un número para ver sus manos.|Choose a stat to see its hands.|Escolha um número para ver as mãos.|Wähle einen Wert, um seine Hände zu sehen.|选择一项数据即可查看对应手牌。|Выберите показатель, чтобы увидеть его раздачи.
Últimas manos|Latest hands|Últimas mãos|Letzte Hände|最近手牌|Последние раздачи
Revisar|Review|Revisar|Analysieren|复盘|Разобрать
Aún no hay sesiones.|No sessions yet.|Ainda não há sessões.|Noch keine Sessions.|还没有牌局。|Сессий пока нет.
Paginación|Pagination|Paginação|Seitennavigation|分页|Страницы
Personalizar|Customize|Personalizar|Anpassen|自定义|Настроить
`);
// Pase de interfaz 0.2.4: primer arranque en tres pasos y detalle de la curva.
addTranslations(`
Elegir archivos|Choose files|Escolher arquivos|Dateien auswählen|选择文件|Выбрать файлы
Importa|Import|Importe|Importieren|导入|Импорт
Repasa|Review|Revise|Durchgehen|复盘|Разбор
Marca|Bookmark|Marque|Markieren|标记|Отметки
Los historiales de tus sesiones terminadas.|The histories of your finished sessions.|Os históricos das suas sessões terminadas.|Die Verläufe deiner beendeten Sessions.|已结束牌局的手牌记录。|Истории завершённых сессий.
Cada mano en el replayer, acción por acción.|Every hand in the replayer, action by action.|Cada mão no replayer, ação por ação.|Jede Hand im Replayer, Aktion für Aktion.|在回放器中逐个行动复盘每手牌。|Каждая раздача в реплеере, действие за действием.
Las decisiones que quieres volver a estudiar.|The decisions you want to study again.|As decisões que você quer estudar de novo.|Die Entscheidungen, die du erneut ansehen willst.|标记想再次研究的决策。|Решения, к которым хочется вернуться.
Mano {0}|Hand {0}|Mão {0}|Hand {0}|第 {0} 手|Раздача {0}
`);
// Lanzamiento: «Pídele a spewtard», título de la ventana y mensajes que llegan del ejecutable.
// spewtard es un nombre propio y no se traduce.
addTranslations(`
Principal|Main|Principal|Hauptprofil|主档案|Основной
aiSuited · Revisión pospartida|aiSuited · Post-session review|aiSuited · Revisão pós-sessão|aiSuited · Nachanalyse|aiSuited · 赛后复盘|aiSuited · Разбор после игры
Pídele a spewtard|Ask spewtard|Peça ao spewtard|Frag spewtard|问问 spewtard|Спросите spewtard
¿Qué le falta a aiSuited? Cuéntalo como se lo dirías en la mesa.|What's aiSuited missing? Say it the way you'd say it at the table.|O que falta no aiSuited? Conte como você diria na mesa.|Was fehlt aiSuited? Sag es so, wie du es am Tisch sagen würdest.|aiSuited 还缺什么？像在牌桌上那样直接说出来。|Чего не хватает aiSuited? Расскажите так, как сказали бы за столом.
spewtard, necesito que aiSuited…|spewtard, I need aiSuited to…|spewtard, preciso que o aiSuited…|spewtard, aiSuited soll…|spewtard，我需要 aiSuited…|spewtard, мне нужно, чтобы aiSuited…
me deje comparar dos sesiones|let me compare two sessions|me deixe comparar duas sessões|zwei Sessions vergleichen können|能对比两场牌局|позволял сравнивать две сессии
Adjuntar capturas|Attach screenshots|Anexar capturas|Screenshots anhängen|附加截图|Прикрепить скриншоты
Opcional · hasta 3 imágenes de 2 MB|Optional · up to 3 images, 2 MB each|Opcional · até 3 imagens de 2 MB|Optional · bis zu 3 Bilder à 2 MB|可选 · 最多 3 张图片，每张 2 MB|Необязательно · до 3 изображений по 2 МБ
Capturas elegidas|Selected screenshots|Capturas escolhidas|Ausgewählte Screenshots|已选截图|Выбранные скриншоты
Solo se envían tu texto y las capturas que elijas.|Only your text and the screenshots you choose are sent.|Só são enviados o seu texto e as capturas que você escolher.|Gesendet werden nur dein Text und die Screenshots, die du auswählst.|只会发送你的文字和你选择的截图。|Отправляются только ваш текст и выбранные вами скриншоты.
Enviar pedido|Send request|Enviar pedido|Wunsch senden|发送请求|Отправить запрос
Quitar {0}|Remove {0}|Remover {0}|{0} entfernen|移除 {0}|Убрать {0}
Elige hasta {0} capturas.|Choose up to {0} screenshots.|Escolha até {0} capturas.|Wähle bis zu {0} Screenshots.|最多选择 {0} 张截图。|Выберите не больше {0} скриншотов.
Cada captura debe pesar menos de 2 MB.|Each screenshot must be under 2 MB.|Cada captura deve ter menos de 2 MB.|Jeder Screenshot muss kleiner als 2 MB sein.|每张截图须小于 2 MB。|Каждый скриншот должен весить меньше 2 МБ.
Escribe el pedido y elige hasta 3 imágenes de 2 MB.|Write your request and choose up to 3 images of 2 MB each.|Escreva o pedido e escolha até 3 imagens de 2 MB.|Schreib deinen Wunsch und wähle bis zu 3 Bilder à 2 MB.|请填写请求，并选择最多 3 张、每张不超过 2 MB 的图片。|Напишите запрос и выберите до 3 изображений по 2 МБ.
Enviando…|Sending…|Enviando…|Wird gesendet…|正在发送…|Отправка…
Hay muchos pedidos. Prueba más tarde.|Too many requests right now. Try again later.|Há muitos pedidos agora. Tente mais tarde.|Gerade kommen zu viele Wünsche an. Versuch es später erneut.|请求太多，请稍后再试。|Сейчас слишком много запросов. Попробуйте позже.
Revisa el texto y usa capturas PNG, JPEG o WebP.|Check your text and use PNG, JPEG or WebP screenshots.|Revise o texto e use capturas PNG, JPEG ou WebP.|Prüfe den Text und verwende Screenshots als PNG, JPEG oder WebP.|请检查文字，并使用 PNG、JPEG 或 WebP 截图。|Проверьте текст и используйте скриншоты PNG, JPEG или WebP.
Pedido recibido en la demo local.|Request received by the local demo.|Pedido recebido na demo local.|Wunsch in der lokalen Demo empfangen.|本地演示已收到请求。|Запрос получен локальной демоверсией.
Pedido recibido. Gracias por la idea.|Request received. Thanks for the idea.|Pedido recebido. Obrigado pela ideia.|Wunsch erhalten. Danke für die Idee.|已收到请求，感谢你的想法。|Запрос получен. Спасибо за идею.
No se pudo confirmar el envío. Tu pedido sigue aquí para reintentar.|Couldn't confirm it was sent. Your request is still here so you can try again.|Não foi possível confirmar o envio. Seu pedido continua aqui para tentar de novo.|Der Versand konnte nicht bestätigt werden. Dein Wunsch bleibt hier, damit du es erneut versuchen kannst.|无法确认是否已发送。你的请求仍保留在这里，可以重试。|Не удалось подтвердить отправку. Запрос остался здесь, можно попробовать снова.
Agrupación desconocida.|Unknown grouping.|Agrupamento desconhecido.|Unbekannte Gruppierung.|未知的分组方式。|Неизвестная группировка.
Archivo inaccesible o mayor de 128 MiB. Selecciona una exportación más pequeña.|The file can't be read or is larger than 128 MiB. Choose a smaller export.|Arquivo inacessível ou maior que 128 MiB. Escolha uma exportação menor.|Datei nicht lesbar oder größer als 128 MiB. Wähle einen kleineren Export.|文件无法读取或超过 128 MiB。请选择较小的导出文件。|Файл недоступен или больше 128 МиБ. Выберите экспорт поменьше.
Biblioteca sin nombre.|The library has no name.|Biblioteca sem nome.|Bibliothek ohne Namen.|牌库没有名称。|У библиотеки нет имени.
Biblioteca sin ubicación local.|The library has no local location.|Biblioteca sem local neste computador.|Bibliothek ohne lokalen Speicherort.|牌库没有本地位置。|У библиотеки нет локального расположения.
Calle desconocida.|Unknown street.|Rodada desconhecida.|Unbekannte Setzrunde.|未知的下注轮。|Неизвестная улица.
Comprueba el acceso a las carpetas y selecciona los archivos originales sin enlaces.|Check folder access and choose the original files, not links.|Verifique o acesso às pastas e escolha os arquivos originais, sem atalhos.|Prüfe den Ordnerzugriff und wähle die Originaldateien ohne Verknüpfungen.|请检查文件夹访问权限，并选择原始文件而不是链接。|Проверьте доступ к папкам и выберите исходные файлы, а не ссылки.
Comprueba que las carpetas estén disponibles y que puedas leer sus archivos originales.|Check that the folders are available and that you can read their original files.|Verifique se as pastas estão disponíveis e se você consegue ler os arquivos originais.|Prüfe, ob die Ordner verfügbar sind und du ihre Originaldateien lesen kannst.|请确认文件夹可用，并且你能读取其中的原始文件。|Убедитесь, что папки доступны и их исходные файлы читаются.
El destino de copias no está disponible.|The backup destination isn't available.|O destino dos backups não está disponível.|Das Sicherungsziel ist nicht verfügbar.|备份目标不可用。|Место для резервных копий недоступно.
El final del periodo debe ser posterior al inicio.|The end date must follow the start date.|A data final deve ser posterior à inicial.|Das Enddatum muss nach dem Startdatum liegen.|结束日期必须晚于开始日期。|Конечная дата должна следовать за начальной.
Elige una carpeta local de historiales terminados.|Choose a local folder with finished hand histories.|Escolha uma pasta local de históricos encerrados.|Wähle einen lokalen Ordner mit Verläufen beendeter Sessions.|请选择存放已结束牌谱的本地文件夹。|Выберите локальную папку с историями завершённых сессий.
Elige una estadística para consultar la muestra.|Choose a stat to see its sample.|Escolha uma estatística para consultar a amostra.|Wähle eine Statistik, um ihre Stichprobe anzusehen.|请选择一个统计项来查看样本。|Выберите показатель, чтобы посмотреть выборку.
Elige un directorio de destino.|Choose a destination folder.|Escolha uma pasta de destino.|Wähle einen Zielordner.|请选择目标文件夹。|Выберите папку назначения.
Elige un perfil.|Choose a profile.|Escolha um perfil.|Wähle ein Profil.|请选择一个档案。|Выберите профиль.
El importe debe ser finito y no negativo.|The amount must be a finite, non-negative number.|O valor deve ser finito e não negativo.|Der Betrag muss endlich und nicht negativ sein.|金额必须是有限的非负数。|Сумма должна быть конечной и неотрицательной.
El jugador propio o su número de cartas es ambiguo.|It's unclear which player is you or how many hole cards you have.|Não dá para saber qual é o seu jogador ou quantas cartas ele tem.|Es ist unklar, welcher Spieler du bist oder wie viele Karten du hast.|无法确定哪位玩家是你，或你的底牌数量。|Неясно, какой игрок ваш или сколько у него карт.
El paso no pertenece a una mano de la biblioteca.|That step doesn't belong to a hand in the library.|Esse passo não pertence a uma mão da biblioteca.|Dieser Schritt gehört zu keiner Hand der Bibliothek.|该步骤不属于牌库中的任何一手牌。|Этот шаг не относится ни к одной раздаче библиотеки.
El RAR no contiene archivos.|The RAR has no files.|O RAR não contém arquivos.|Das RAR enthält keine Dateien.|RAR 中没有文件。|В RAR нет файлов.
El resumen carece de identificador o resultado personal reconocible.|The summary has no recognizable tournament ID or personal result.|O resumo não tem identificador nem resultado pessoal reconhecível.|Die Turnierzusammenfassung hat keine erkennbare ID und kein eigenes Ergebnis.|总结中没有可识别的编号或个人成绩。|В итогах турнира нет узнаваемого номера или личного результата.
El texto supera los 32 MiB. Divide la exportación por sesiones.|The text is over 32 MiB. Split the export by session.|O texto passa de 32 MiB. Divida a exportação por sessões.|Der Text ist größer als 32 MiB. Teile den Export nach Sessions auf.|文本超过 32 MiB。请按牌局拆分导出。|Текст больше 32 МиБ. Разделите экспорт по сессиям.
Estadística desconocida.|Unknown stat.|Estatística desconhecida.|Unbekannte Statistik.|未知的统计项。|Неизвестный показатель.
Esta mano no está en la biblioteca.|This hand isn't in the library.|Esta mão não está na biblioteca.|Diese Hand ist nicht in der Bibliothek.|这手牌不在牌库中。|Этой раздачи нет в библиотеке.
Esta modalidad aún no tiene soporte para esa sala y formato.|This game isn't supported yet for that room and format.|Esta modalidade ainda não é suportada para essa sala e esse formato.|Diese Spielart wird für diesen Pokerraum und dieses Format noch nicht unterstützt.|该牌种暂不支持此扑克室和格式。|Эта дисциплина пока не поддерживается для этого покер-рума и формата.
Etiqueta o nota demasiado extensa.|Tag or note is too long.|Etiqueta ou nota longa demais.|Label oder Notiz ist zu lang.|标签或笔记过长。|Метка или заметка слишком длинная.
Falta el jugador propio. Exporta el historial personal desde la sala.|Your player is missing. Export your own hand history from the room.|Falta o seu jogador. Exporte o histórico pessoal pela sala.|Der eigene Spieler fehlt. Exportiere deinen persönlichen Verlauf aus dem Pokerraum.|缺少你本人的玩家信息。请从扑克室导出个人牌谱。|Нет вашего игрока. Экспортируйте личную историю из покер-рума.
Faltan acciones, cartas válidas o un reparto verificable. Exporta la mano terminada.|Actions, valid cards or a verifiable deal are missing. Export the finished hand.|Faltam ações, cartas válidas ou uma distribuição verificável. Exporte a mão encerrada.|Es fehlen Aktionen, gültige Karten oder ein nachprüfbarer Deal. Exportiere die beendete Hand.|缺少行动、有效牌张或可验证的发牌。请导出已结束的手牌。|Не хватает действий, корректных карт или проверяемой раздачи. Экспортируйте завершённую раздачу.
Faltan las cartas del jugador. Exporta el historial personal desde la sala.|Your hole cards are missing. Export your own hand history from the room.|Faltam as cartas do jogador. Exporte o histórico pessoal pela sala.|Die Karten des Spielers fehlen. Exportiere deinen persönlichen Verlauf aus dem Pokerraum.|缺少玩家的底牌。请从扑克室导出个人牌谱。|Нет карт игрока. Экспортируйте личную историю из покер-рума.
Falta una fecha de juego válida en el historial.|The hand history has no valid play date.|Falta uma data de jogo válida no histórico.|Im Verlauf fehlt ein gültiges Spieldatum.|牌谱中缺少有效的对局日期。|В истории нет корректной даты игры.
Fecha fuera de rango.|Date out of range.|Data fora do intervalo.|Datum außerhalb des zulässigen Bereichs.|日期超出范围。|Дата вне допустимого диапазона.
Formato de repetición desconocido.|Unknown replay format.|Formato de replay desconhecido.|Unbekanntes Wiedergabeformat.|未知的回放格式。|Неизвестный формат повтора.
Formato sin reconocer. Selecciona el historial o resumen original exportado por la sala.|Format not recognized. Choose the original hand history or summary exported by the room.|Formato não reconhecido. Escolha o histórico ou resumo original exportado pela sala.|Format nicht erkannt. Wähle den originalen Verlauf oder die Turnierzusammenfassung aus dem Pokerraum.|无法识别格式。请选择扑克室导出的原始牌谱或总结。|Формат не распознан. Выберите исходную историю или итоги турнира, выгруженные покер-румом.
Identificador de torneo no válido.|Invalid tournament ID.|Identificador de torneio inválido.|Ungültige Turnier-ID.|锦标赛编号无效。|Неверный номер турнира.
Indica la misma moneda que documenta la sala.|Enter the same currency the room records.|Informe a mesma moeda que a sala registra.|Gib dieselbe Währung an, die der Pokerraum ausweist.|请填写与扑克室记录相同的货币。|Укажите ту же валюту, что указана у покер-рума.
La biblioteca seleccionada ha cambiado.|The selected library has changed.|A biblioteca selecionada mudou.|Die ausgewählte Bibliothek hat sich geändert.|所选牌库已更改。|Выбранная библиотека изменилась.
La biblioteca ya ha cambiado.|The library has already changed.|A biblioteca já mudou.|Die Bibliothek hat sich bereits geändert.|牌库已经更改。|Библиотека уже изменилась.
La carpeta supera 100.000 elementos. Elige subcarpetas más pequeñas.|The folder has more than 100,000 items. Choose smaller subfolders.|A pasta passa de 100.000 itens. Escolha subpastas menores.|Der Ordner enthält mehr als 100.000 Elemente. Wähle kleinere Unterordner.|文件夹超过 100,000 个项目。请选择较小的子文件夹。|В папке больше 100 000 элементов. Выберите подпапки поменьше.
La copia no corresponde al esquema de esta versión de aiSuited.|This backup doesn't match the schema of this version of aiSuited.|O backup não corresponde ao esquema desta versão do aiSuited.|Die Sicherung passt nicht zum Schema dieser aiSuited-Version.|该备份与此版本 aiSuited 的数据结构不匹配。|Копия не соответствует схеме этой версии aiSuited.
La entrada RAR no pudo extraerse. Prueba con el historial original.|The RAR entry couldn't be extracted. Try the original hand history.|Não foi possível extrair o arquivo do RAR. Tente com o histórico original.|Der RAR-Eintrag ließ sich nicht entpacken. Versuch es mit dem Originalverlauf.|无法解压 RAR 中的文件。请改用原始牌谱。|Не удалось извлечь файл из RAR. Попробуйте исходную историю.
La regla excede el límite de 32 condiciones o cuatro grupos anidados.|The rule goes over the limit of 32 conditions or four nested groups.|A regra passa do limite de 32 condições ou quatro grupos aninhados.|Die Regel überschreitet das Limit von 32 Bedingungen oder vier verschachtelten Gruppen.|规则超出了 32 个条件或 4 层嵌套分组的上限。|Правило превышает предел в 32 условия или четыре вложенные группы.
La repetición comprimida está incompleta.|The compressed replay is incomplete.|O replay compactado está incompleto.|Die komprimierte Wiedergabe ist unvollständig.|压缩的回放数据不完整。|Сжатый повтор неполный.
La repetición comprimida excede el tamaño admitido.|The compressed replay is over the allowed size.|O replay compactado passa do tamanho permitido.|Die komprimierte Wiedergabe überschreitet die zulässige Größe.|压缩的回放数据超出允许大小。|Сжатый повтор превышает допустимый размер.
La repetición de esta mano está dañada.|This hand's replay is damaged.|O replay desta mão está danificado.|Die Wiedergabe dieser Hand ist beschädigt.|这手牌的回放数据已损坏。|Повтор этой раздачи повреждён.
La repetición de esta mano excede el tamaño admitido.|This hand's replay is over the allowed size.|O replay desta mão passa do tamanho permitido.|Die Wiedergabe dieser Hand überschreitet die zulässige Größe.|这手牌的回放数据超出允许大小。|Повтор этой раздачи превышает допустимый размер.
La repetición de esta mano tiene un formato desconocido.|This hand's replay has an unknown format.|O replay desta mão tem um formato desconhecido.|Die Wiedergabe dieser Hand hat ein unbekanntes Format.|这手牌的回放格式未知。|У повтора этой раздачи неизвестный формат.
La ruta de la carpeta no se puede guardar.|The folder path can't be saved.|O caminho da pasta não pode ser salvo.|Der Ordnerpfad kann nicht gespeichert werden.|无法保存文件夹路径。|Путь к папке нельзя сохранить.
La selección admite hasta 2.000 manos.|A selection can hold up to 2,000 hands.|A seleção aceita até 2.000 mãos.|Eine Auswahl umfasst höchstens 2.000 Hände.|所选范围最多 2,000 手牌。|В выборке может быть до 2 000 раздач.
La selección supera 100.000 elementos. Elige subcarpetas más pequeñas.|The selection has more than 100,000 items. Choose smaller subfolders.|A seleção passa de 100.000 itens. Escolha subpastas menores.|Die Auswahl enthält mehr als 100.000 Elemente. Wähle kleinere Unterordner.|所选内容超过 100,000 个项目。请选择较小的子文件夹。|В выборке больше 100 000 элементов. Выберите подпапки поменьше.
Las preferencias deben ser un objeto JSON de hasta 1 MiB.|Preferences must be a JSON object of up to 1 MiB.|As preferências devem ser um objeto JSON de até 1 MiB.|Die Einstellungen müssen ein JSON-Objekt bis 1 MiB sein.|偏好设置必须是不超过 1 MiB 的 JSON 对象。|Настройки должны быть JSON-объектом размером до 1 МиБ.
La ubicación elegida no se puede guardar.|The chosen location can't be saved.|O local escolhido não pode ser salvo.|Der gewählte Speicherort kann nicht gespeichert werden.|无法保存所选位置。|Выбранное расположение нельзя сохранить.
Mes inválido.|Invalid month.|Mês inválido.|Ungültiger Monat.|月份无效。|Неверный месяц.
Muestra desconocida.|Unknown sample.|Amostra desconhecida.|Unbekannte Stichprobe.|未知的样本。|Неизвестная выборка.
No se pudieron leer los perfiles.|Couldn't read the profiles.|Não foi possível ler os perfis.|Die Profile konnten nicht gelesen werden.|无法读取档案。|Не удалось прочитать профили.
No se pudo cambiar de perfil.|Couldn't switch profile.|Não foi possível trocar de perfil.|Das Profil konnte nicht gewechselt werden.|无法切换档案。|Не удалось сменить профиль.
No se pudo completar la operación en la biblioteca.|Couldn't complete the operation in the library.|Não foi possível concluir a operação na biblioteca.|Der Vorgang in der Bibliothek konnte nicht abgeschlossen werden.|无法在牌库中完成操作。|Не удалось выполнить операцию в библиотеке.
No se pudo comprobar la disponibilidad para estudiar.|Couldn't check whether you can study right now.|Não foi possível verificar se dá para estudar agora.|Es konnte nicht geprüft werden, ob Lernen gerade möglich ist.|无法确认当前能否复盘。|Не удалось проверить, доступен ли сейчас разбор.
No se pudo escribir la copia automática. Comprueba el destino y el espacio libre.|Couldn't write the automatic backup. Check the destination and free space.|Não foi possível gravar o backup automático. Verifique o destino e o espaço livre.|Die automatische Sicherung konnte nicht geschrieben werden. Prüfe Ziel und freien Speicher.|无法写入自动备份。请检查目标位置和剩余空间。|Не удалось записать автоматическую копию. Проверьте место назначения и свободное место.
No se pudo leer una mano completa. Vuelve a exportarla al terminar la sesión.|Couldn't read a complete hand. Export it again once the session is over.|Não foi possível ler uma mão completa. Exporte de novo ao terminar a sessão.|Eine vollständige Hand konnte nicht gelesen werden. Exportiere sie nach dem Ende der Session erneut.|无法读取完整的一手牌。请在牌局结束后重新导出。|Не удалось прочитать раздачу целиком. Экспортируйте её снова после окончания сессии.
No se pudo preparar la sesión de ejemplo.|Couldn't prepare the example session.|Não foi possível preparar a sessão de exemplo.|Die Beispiel-Session konnte nicht vorbereitet werden.|无法准备示例牌局。|Не удалось подготовить пример сессии.
Periodo mensual inválido.|Invalid monthly period.|Período mensal inválido.|Ungültiger Monatszeitraum.|月度时间范围无效。|Неверный месячный период.
Plataforma sin verificación de clientes.|This platform can't check for poker clients.|Esta plataforma não verifica clientes de poker.|Auf dieser Plattform werden Poker-Clients nicht geprüft.|此平台无法检查扑克客户端。|На этой платформе проверка покерных клиентов недоступна.
Primero marca esta decisión.|Bookmark this decision first.|Marque esta decisão primeiro.|Markiere diese Entscheidung zuerst.|请先标记这个决策。|Сначала отметьте это решение.
RAR ilegible o fuera de los límites. Exporta un único volumen sin contraseña.|The RAR can't be read or is over the limits. Export a single volume without a password.|RAR ilegível ou fora dos limites. Exporte um único volume sem senha.|RAR nicht lesbar oder über den Grenzwerten. Exportiere ein einzelnes Volume ohne Passwort.|RAR 无法读取或超出限制。请导出无密码的单卷文件。|RAR не читается или превышает ограничения. Экспортируйте один том без пароля.
Resultado desconocido.|Unknown result.|Resultado desconhecido.|Unbekanntes Ergebnis.|未知的结果。|Неизвестный результат.
Resumen de torneo incompleto. Exporta el resumen final de la sala.|Incomplete tournament summary. Export the final summary from the room.|Resumo de torneio incompleto. Exporte o resumo final pela sala.|Unvollständige Turnierzusammenfassung. Exportiere die abschließende Zusammenfassung aus dem Pokerraum.|锦标赛总结不完整。请从扑克室导出最终总结。|Итоги турнира неполные. Экспортируйте финальные итоги из покер-рума.
Ruta no válida.|Invalid path.|Caminho inválido.|Ungültiger Pfad.|路径无效。|Неверный путь.
Sala desconocida.|Unknown room.|Sala desconhecida.|Unbekannter Pokerraum.|未知的扑克室。|Неизвестный покер-рум.
Secuencia de acciones inválida.|Invalid action sequence.|Sequência de ações inválida.|Ungültige Aktionsfolge.|行动顺序无效。|Неверная последовательность действий.
Selecciona una copia distinta de la biblioteca abierta.|Choose a backup other than the open library.|Escolha um backup diferente da biblioteca aberta.|Wähle eine andere Sicherung als die geöffnete Bibliothek.|请选择与当前牌库不同的备份。|Выберите копию, отличную от открытой библиотеки.
Selecciona una copia local de aiSuited.|Choose a local aiSuited backup.|Escolha um backup local do aiSuited.|Wähle eine lokale aiSuited-Sicherung.|请选择本地的 aiSuited 备份。|Выберите локальную копию aiSuited.
Solo se pueden completar importes que la sala no ha informado.|You can only fill in amounts the room didn't report.|Só é possível completar valores que a sala não informou.|Du kannst nur Beträge ergänzen, die der Pokerraum nicht angegeben hat.|只能补填扑克室未提供的金额。|Можно дополнить только суммы, которых нет в данных покер-рума.
SQLite detectó daños en esta copia.|SQLite found damage in this backup.|O SQLite detectou danos neste backup.|SQLite hat Schäden in dieser Sicherung erkannt.|SQLite 检测到此备份已损坏。|SQLite обнаружил повреждения в этой копии.
Valor de filtro demasiado largo.|Filter value is too long.|Valor de filtro longo demais.|Filterwert ist zu lang.|筛选值过长。|Значение фильтра слишком длинное.
Ya existe una copia con ese nombre.|A backup with that name already exists.|Já existe um backup com esse nome.|Eine Sicherung mit diesem Namen existiert bereits.|已存在同名备份。|Копия с таким именем уже существует.
ZIP vacío o ilegible. Vuelve a exportar el historial.|The ZIP is empty or can't be read. Export the hand history again.|ZIP vazio ou ilegível. Exporte o histórico de novo.|ZIP leer oder nicht lesbar. Exportiere den Verlauf erneut.|ZIP 为空或无法读取。请重新导出牌谱。|ZIP пуст или не читается. Экспортируйте историю заново.
`);
addTranslations(`
Buscar|Search|Buscar|Suchen|搜索|Поиск
Bote 3bet|3-bet pot|Pote 3-bet|3-Bet-Pot|3-bet 底池|3-бет банк
Sin botes 3bet|Exclude 3-bet pots|Sem potes 3-bet|Ohne 3-Bet-Pots|排除 3-bet 底池|Без 3-бет банков
Bote mínimo|Minimum pot|Pote mínimo|Mindestpot|最小底池|Минимальный банк
Bote mínimo (bb)|Minimum pot (bb)|Pote mínimo (bb)|Mindestpot (BB)|最小底池 (bb)|Минимальный банк (бб)
PKO en el nombre del torneo|PKO in tournament name|PKO no nome do torneio|PKO im Turniernamen|赛事名称中标明 PKO|PKO в названии турнира
Di walk desde la SB|Gave a walk from SB|Dei walk no SB|Walk aus dem SB gegeben|小盲位弃牌让大盲获胜|Отдал банк без борьбы с SB
Completé la SB|Completed the SB|Completei o SB|Im SB aufgefüllt|小盲位补齐|Дополнил на SB
SB sin acción previa|Unopened pot in SB|Pote sem ação anterior no SB|Ungeöffneter Pot im SB|前面都弃牌到小盲位|Все сбросили до SB
Defendí BB contra BTN|Defended BB vs BTN|Defendi o BB contra o BTN|BB gegen BTN verteidigt|大盲位对按钮位防守|Защита BB против BTN
BB ante apertura del BTN|BB facing a BTN open|BB contra abertura do BTN|BB gegen BTN-Open|大盲位面对按钮位开池|BB против открытия BTN
Stack inicial|Starting stack|Stack inicial|Startstack|起始筹码|Начальный стек
Stack mínimo (bb)|Minimum stack (bb)|Stack mínimo (bb)|Mindeststack (BB)|最小筹码 (bb)|Минимальный стек (бб)
Stack máximo (bb)|Maximum stack (bb)|Stack máximo (bb)|Höchststack (BB)|最大筹码 (bb)|Максимальный стек (бб)
Busca en tus manos|Search your hands|Busque nas suas mãos|Eigene Hände suchen|搜索自己的手牌|Поиск по своим раздачам
Escribe una jugada con tus palabras|Describe a play in your own words|Descreva uma jogada com suas palavras|Spielzug eingeben, z. B. call river BB|输入打法，例如 call river BB|Введите действие, например call river BB
Prueba con|Try|Experimente|Beispiele|试试|Примеры
BB vs BTN 20–40 bb|BB vs BTN 20–40 bb|BB vs BTN 20–40 bb|BB vs BTN 20–40 bb|BB vs BTN 20–40 bb|BB vs BTN 20–40 bb
Fold a la c-bet del flop|Fold to flop c-bet|Fold vs c-bet flop|Fold vs c-bet flop|Fold vs c-bet flop|Fold vs c-bet flop
AKs cash|AKs cash|AKs cash|AKs cash|AKs cash|AKs cash
Pagué en el river y perdí|I called the river and lost|Paguei no river e perdi|call river lost|call river lost|call river lost
Tu biblioteca está vacía. Importa una sesión o prueba la búsqueda con manos de ejemplo.|Your library is empty. Import a session or try searching sample hands.|Sua biblioteca está vazia. Importe uma sessão ou teste a busca com mãos de exemplo.|Deine Bibliothek ist leer. Importiere eine Session oder teste die Suche mit Beispielhänden.|牌库为空。导入一场牌局或使用示例手牌测试搜索。|Библиотека пуста. Импортируйте сессию или попробуйте поиск на примерах.
Abrir cuatro manos de ejemplo|Open four sample hands|Abrir quatro mãos de exemplo|Vier Beispielhände öffnen|打开四手示例牌|Открыть четыре примера
Corregir|Edit search|Corrigir|Suche ändern|修改搜索|Исправить запрос
Editar filtro|Edit filter|Editar filtro|Filter bearbeiten|编辑筛选|Изменить фильтр
Entendí «{0}».|Matched “{0}”.|Entendi «{0}».|Erkannt „{0}“.|识别条件为“{0}”。|Распознано «{0}».
No reconocí «{0}». No apliqué ningún filtro.|I didn't understand “{0}”. No filter was applied.|Não reconheci «{0}». Nenhum filtro foi aplicado.|„{0}“ nicht erkannt. Kein Filter angewendet.|无法识别“{0}”。未应用筛选。|Не удалось распознать «{0}». Фильтр не применён.
Revisa las condiciones. No entendí la frase completa.|Check the conditions. I couldn't match the whole search.|Confira as condições. Não entendi a frase inteira.|Prüfe die Bedingungen. Die Suche war nicht eindeutig.|请检查条件。未能识别完整请求。|Проверьте условия. Не удалось распознать запрос целиком.
Entendí: {0}|Understood: {0}|Entendi: {0}|Verstanden: {0}|已理解：{0}|Понял: {0}
No entendí: {0}|Not understood: {0}|Não entendi: {0}|Nicht verstanden: {0}|未理解：{0}|Не понял: {0}
«{0}» cambia el sentido de la frase. No apliqué ningún filtro.|“{0}” changes the meaning of the search. No filter was applied.|«{0}» muda o sentido da frase. Nenhum filtro foi aplicado.|„{0}“ ändert den Sinn der Suche. Kein Filter angewendet.|“{0}”会改变搜索的意思。未应用筛选。|«{0}» меняет смысл запроса. Фильтр не применён.
«{0}» describe lo que hizo otro jugador. No apliqué ningún filtro.|“{0}” describes another player's action. No filter was applied.|«{0}» descreve o que outro jogador fez. Nenhum filtro foi aplicado.|„{0}“ beschreibt die Aktion eines anderen Spielers. Kein Filter angewendet.|“{0}”描述的是其他玩家的行动。未应用筛选。|«{0}» описывает действие другого игрока. Фильтр не применён.
«{0}» se puede leer de más de una manera. No apliqué ningún filtro.|“{0}” can be read more than one way. No filter was applied.|«{0}» pode ser lido de mais de uma forma. Nenhum filtro foi aplicado.|„{0}“ ist mehrdeutig. Kein Filter angewendet.|“{0}”有多种理解方式。未应用筛选。|«{0}» можно понять по-разному. Фильтр не применён.
`);
addTranslations(`
Robo sin oposición|Uncontested steal|Roubo sem oposição|Steal ohne Gegenwehr|无人跟注的偷盲|Кража блайндов без сопротивления
Proyecto de color fallido|Missed flush draw|Projeto de flush que não completou|Geplatzter Flushdraw|未完成的同花听牌|Незакрывшееся флеш-дро
Bote con una subida preflop|Single-raised pot|Pote com um aumento pré-flop|Pot mit einem Raise vor dem Flop|翻前单次加注底池|Банк с одним рейзом на префлопе
Bote 4bet|4-bet pot|Pote 4-bet|4-Bet-Pot|4-bet 底池|4-бет банк
Bote de squeeze|Squeeze pot|Pote de squeeze|Squeeze-Pot|挤压底池|Банк со сквизом
C-bet retrasada|Delayed c-bet|C-bet atrasada|Verzögerte C-Bet|延迟持续下注|Отложенный контбет
Limp detrás de otro limp|Limp behind another limper|Limp atrás de outro limp|Limp hinter einem anderen Limper|跟在他人溜入后溜入|Лимп после чужого лимпа
Call a una subida preflop|Called a single preflop raise|Call em um aumento pré-flop|Call gegen einen Raise vor dem Flop|翻前跟注单次加注|Колл одного рейза на префлопе
Proyecto de escalera fallido|Missed straight draw|Projeto de sequência que não completou|Geplatzter Straßendraw|未完成的顺子听牌|Незакрывшееся стрит-дро
Proyecto fallido|Missed draw|Projeto que não completou|Geplatzter Draw|未完成的听牌|Незакрывшееся дро
Bote multiway|Multiway pot|Pote multiway|Multiway-Pot|多人底池|Мультивей банк
Bote heads-up|Heads-up pot|Pote heads-up|Heads-up-Pot|单挑底池|Банк один на один
{0} jugadores en el flop|{0} players on the flop|{0} jogadores no flop|{0} Spieler am Flop|翻牌圈 {0} 名玩家|{0} игроков на флопе
Bote final|Final pot|Pote final|Endpot|最终底池|Итоговый банк
Dobles parejas|Two pair|Dois pares|Zwei Paare|两对|Две пары
Trío|Trips|Trinca|Drilling|三条|Трипс
Escalera|Straight|Sequência|Straße|顺子|Стрит
Proyecto de color|Flush draw|Projeto de flush|Flushdraw|同花听牌|Флеш-дро
Proyecto de escalera|Straight draw|Projeto de sequência|Straßendraw|顺子听牌|Стрит-дро
Proyecto de escalera abierto|Open-ended straight draw|Projeto de sequência aberto|Beidseitiger Straßendraw|两头顺听牌|Двустороннее стрит-дро
Farol en el river|River bluff|Blefe no river|Bluff am River|河牌诈唬|Блеф на ривере
All-in pagado|Called all-in|All-in pago|Gecallter All-in|被跟注的全下|Оплаченный олл-ин
Donk en contra|Facing a donk bet|Diante de um donk|Gegen eine Donk-Bet|面对领先下注|Против донк-бета
Probe en contra|Facing a probe bet|Diante de um probe|Gegen eine Probe-Bet|面对试探下注|Против проб-бета
Overbet en contra|Facing an overbet|Diante de um overbet|Gegen eine Overbet|面对超池下注|Против овербета
Frente a un squeeze|Facing a squeeze|Diante de um squeeze|Gegen einen Squeeze|面对挤压|Против сквиза
Call a un squeeze|Called a squeeze|Call em um squeeze|Call gegen einen Squeeze|跟注挤压|Колл сквиза
Fold a un squeeze|Folded to a squeeze|Fold para um squeeze|Fold gegen einen Squeeze|面对挤压弃牌|Фолд на сквиз
Call a un 4-bet|Called a 4-bet|Call em um 4-bet|Call gegen eine 4-Bet|跟注 4-bet|Колл 4-бета
Sin ver el flop|Didn't see the flop|Sem ver o flop|Ohne Flop|未看翻牌|Без флопа
Ciega contra ciega|Blind vs blind|Blind contra blind|Blind gegen Blind|盲注对盲注|Блайнд против блайнда
Mis frases|My phrases|Minhas frases|Meine Ausdrücke|我的短语|Мои фразы
Palabra o frase|Word or phrase|Palavra ou frase|Wort oder Ausdruck|词语或短语|Слово или фраза
Enseñar una frase|Teach a phrase|Ensinar uma frase|Ausdruck beibringen|教一个短语|Добавить фразу
Editar atajo|Edit shortcut|Editar atalho|Kürzel bearbeiten|编辑快捷短语|Изменить сокращение
Guardar como atajo|Save as shortcut|Salvar como atalho|Als Kürzel speichern|保存为快捷短语|Сохранить как сокращение
En práctica, los atajos se borran al salir.|Practice shortcuts are cleared when you leave practice mode.|Os atalhos de treino são apagados ao sair do modo de treino.|Beim Verlassen des Übungsmodus werden die dort erstellten Kürzel gelöscht.|退出练习模式时会清除练习中保存的快捷短语。|При выходе из режима тренировки сохранённые в нём фразы удаляются.
Guarda una palabra o frase completa para este filtro. Solo se usará en este perfil.|Save a word or a whole phrase for this filter. It works only in this profile.|Salve uma palavra ou frase inteira para este filtro. Ela só vale neste perfil.|Speichere ein Wort oder einen ganzen Ausdruck für diesen Filter. Er gilt nur in diesem Profil.|为此筛选条件保存一个词或完整短语，仅在此个人资料中使用。|Сохраните слово или целую фразу для этого фильтра. Она будет работать только в этом профиле.
Elige al menos una condición.|Choose at least one condition.|Escolha ao menos uma condição.|Wähle mindestens eine Bedingung.|请至少选择一个条件。|Выберите хотя бы одно условие.
Más condiciones|More conditions|Mais condições|Weitere Bedingungen|更多条件|Другие условия
Compartir atajo|Share shortcut|Compartilhar atalho|Kürzel teilen|分享快捷短语|Поделиться сокращением
Importar atajo|Import shortcut|Importar atalho|Kürzel importieren|导入快捷短语|Импортировать сокращение
Comparte solo la frase y sus condiciones. Revisa que no contengan datos personales.|Only the phrase and its conditions are shared. Check for personal details first.|Compartilhe só a frase e as condições. Verifique se não há dados pessoais.|Nur Ausdruck und Bedingungen werden geteilt. Prüfe sie auf persönliche Daten.|仅分享短语和条件。请检查是否含有个人信息。|Публикуются только фраза и условия. Проверьте, нет ли в них личных данных.
Copiar texto|Copy text|Copiar texto|Text kopieren|复制文本|Скопировать текст
Texto copiado.|Text copied.|Texto copiado.|Text kopiert.|文本已复制。|Текст скопирован.
Selecciona y copia el texto.|Select and copy the text.|Selecione e copie o texto.|Markiere und kopiere den Text.|请选择并复制文本。|Выделите и скопируйте текст.
Revisar atajo|Review shortcut|Revisar atalho|Kürzel prüfen|检查快捷短语|Проверить сокращение
Pega el texto del atajo|Paste the shortcut text|Cole o texto do atalho|Text des Kürzels einfügen|粘贴快捷短语文本|Вставьте текст сокращения
Todavía no has guardado frases en este perfil.|No saved phrases in this profile yet.|Você ainda não salvou frases neste perfil.|Noch keine Ausdrücke in diesem Profil gespeichert.|此个人资料尚无保存的短语。|В этом профиле пока нет сохранённых фраз.
Confirmar eliminación|Confirm removal|Confirmar exclusão|Löschen bestätigen|确认删除|Подтвердить удаление
No se pudo abrir el vocabulario.|Could not open your vocabulary.|Não foi possível abrir o vocabulário.|Wortschatz konnte nicht geöffnet werden.|无法打开词汇表。|Не удалось открыть словарь.
Revisa la frase y las condiciones.|Check the phrase and conditions.|Confira a frase e as condições.|Prüfe den Ausdruck und die Bedingungen.|请检查短语和条件。|Проверьте фразу и условия.
La app ya reconoce esta expresión. Elige otra.|The app already recognizes this expression. Choose another.|O app já reconhece essa expressão. Escolha outra.|Die App kennt diesen Ausdruck bereits. Wähle einen anderen.|应用已识别此表达，请换一个。|Приложение уже знает это выражение. Выберите другое.
Ya tienes ese atajo. Edítalo o elige otra frase.|You already have this shortcut. Edit it or choose another phrase.|Você já tem esse atalho. Edite ou escolha outra frase.|Das Kürzel ist vergeben. Bearbeite es oder wähle einen anderen Ausdruck.|快捷短语已存在。请编辑它或使用其他短语。|Такое сокращение уже есть. Измените его или выберите другую фразу.
El atajo ya no está en este perfil.|This shortcut is no longer in this profile.|O atalho não está mais neste perfil.|Dieses Kürzel gibt es im Profil nicht mehr.|此快捷短语已不在当前个人资料中。|В этом профиле больше нет такого сокращения.
Se alcanzó el límite de 200 atajos.|The limit of 200 shortcuts has been reached.|O limite de 200 atalhos foi atingido.|Das Limit von 200 Kürzeln ist erreicht.|已达到 200 个快捷短语的上限。|Достигнут лимит в 200 сокращений.
`);
addTranslations(`
Frases de ejemplo|Sample phrases|Frases de exemplo|Beispielsätze|示例语句|Примеры фраз
Escenarios|Scenarios|Cenários|Szenarien|场景|Сценарии
Buscar escenarios|Find scenarios|Buscar cenários|Szenarien suchen|查找场景|Искать сценарии
Busca por nombre, autor o jugada|Search by name, author or play|Busque por nome, autor ou jogada|Nach Name, Autor oder Spielzug suchen|按名称、作者或打法搜索|Поиск по названию, автору или действию
No hay escenarios para esta búsqueda.|No scenarios match your search.|Nenhum cenário encontrado.|Keine passenden Szenarien.|没有符合条件的场景。|Подходящих сценариев нет.
Importar escenario|Import scenario|Importar cenário|Szenario importieren|导入场景|Импортировать сценарий
Guardar escenario|Save scenario|Salvar cenário|Szenario speichern|保存场景|Сохранить сценарий
Compartir escenario|Share scenario|Compartilhar cenário|Szenario teilen|分享场景|Поделиться сценарием
Copiar escenario|Copy scenario|Copiar cenário|Szenario kopieren|复制场景|Скопировать сценарий
Escenario copiado.|Scenario copied.|Cenário copiado.|Szenario kopiert.|已复制场景。|Сценарий скопирован.
Volver|Back|Voltar|Zurück|返回|Назад
Usa la opción Copiar del texto seleccionado.|Use Copy on the selected text.|Use Copiar no texto selecionado.|Kopiere den markierten Text.|请复制选中的文字。|Скопируйте выделенный текст.
Este escenario ya está en tu colección.|This scenario is already in your collection.|Este cenário já está na sua coleção.|Dieses Szenario ist bereits in deiner Sammlung.|该场景已在收藏中。|Этот сценарий уже в вашей коллекции.
El escenario contiene identificadores privados. Crea una variante sin ellos.|This scenario contains private IDs. Create a version without them.|O cenário contém IDs privados. Crie uma variante sem eles.|Das Szenario enthält private IDs. Erstelle eine Variante ohne sie.|场景包含私人标识，请创建不含标识的版本。|Сценарий содержит личные идентификаторы. Создайте вариант без них.
Revisa el nombre y las condiciones. Las fechas son fijas. Comparte solo esta definición.|Check the name and conditions. Dates are fixed. Share only this definition.|Confira o nome e as condições. As datas são fixas. Compartilhe só esta definição.|Prüfe Name und Bedingungen. Daten sind fest. Teile nur diese Definition.|检查名称和条件。日期固定。仅分享此定义。|Проверьте название и условия. Даты фиксированы. Делитесь только этим описанием.
Quien la reciba puede pegarla en Resumen → Escenarios → Importar escenario.|Paste it in Overview → Scenarios → Import scenario.|Cole em Resumo → Cenários → Importar cenário.|Unter Übersicht → Szenarien → Szenario importieren einfügen.|在概览 → 场景 → 导入场景中粘贴。|Вставьте в Обзоре → Сценарии → Импортировать сценарий.
En mesa|In play|Na mesa|Gesetzt|已投入|Внесено
Clásico|Classic|Clássico|Klassisch|经典|Классика
Diseño|Layout|Layout|Layout|布局|Макет
Tamaño|Size|Tamanho|Größe|尺寸|Размер
Compartir mano|Share hand|Compartilhar mão|Hand teilen|分享手牌|Поделиться раздачей
Tu decisión|Your decision|Sua decisão|Deine Entscheidung|你的决策|Ваше решение
Decisión {0}|Decision {0}|Decisão {0}|Entscheidung {0}|决策 {0}|Решение {0}
Compartir…|Share…|Compartilhar…|Teilen…|分享…|Поделиться…
Copiar imagen|Copy image|Copiar imagem|Bild kopieren|复制图片|Копировать изображение
Guardar PNG|Save PNG|Salvar PNG|PNG speichern|保存 PNG|Сохранить PNG
Imagen guardada.|Image saved.|Imagem salva.|Bild gespeichert.|图片已保存。|Изображение сохранено.
Imagen copiada.|Image copied.|Imagem copiada.|Bild kopiert.|图片已复制。|Изображение скопировано.
¿Qué harías tú?|What would you do?|O que você faria?|Was würdest du tun?|你会怎么打？|Как бы вы сыграли?
Tú|You|Você|Du|你|Вы
Mostrar en carpeta|Show in folder|Mostrar na pasta|Im Ordner anzeigen|在文件夹中显示|Показать в папке
Ciegas|Blinds|Blinds|Blinds|盲注|Блайнды
Nivel {0}|Level {0}|Nível {0}|Level {0}|第 {0} 级|Уровень {0}
Stacks|Stacks|Stacks|Stacks|筹码|Стэки
Iniciales|Starting|Iniciais|Zu Beginn|初始|В начале
Aportes|Posts|Entradas|Einsätze|强制下注|Взносы
Sin acción|No action|Sem ação|Keine Aktion|无行动|Без действий
Bote|Pot|Pote|Pot|底池|Банк
cobra|collects|recebe|erhält|收取|получает
recupera|gets back|recupera|zurück|退回|возврат
Tu balance|Your change|Seu saldo|Dein Saldo|你的净额|Ваш итог
Mano completa|Full hand|Mão completa|Ganze Hand|完整手牌|Вся раздача
Mano completa con resultado|Full hand with result|Mão completa com resultado|Ganze Hand mit Ergebnis|完整手牌和结果|Вся раздача с результатом
Contenido|Content|Conteúdo|Inhalt|内容|Содержание
Importes originales|Original amounts|Valores originais|Originalbeträge|原始金额|Исходные суммы
Guardar todos los PNG|Save all PNGs|Salvar todos os PNGs|Alle PNGs speichern|保存全部 PNG|Сохранить все PNG
Compartir todas|Share all|Compartilhar todas|Alle teilen|分享全部|Поделиться всеми
Compartir esta imagen|Share this image|Compartilhar esta imagem|Dieses Bild teilen|分享此图片|Поделиться этим изображением
Copiar esta imagen|Copy this image|Copiar esta imagem|Dieses Bild kopieren|复制此图片|Копировать это изображение
Imágenes guardadas.|Images saved.|Imagens salvas.|Bilder gespeichert.|图片已保存。|Изображения сохранены.
No se pudieron guardar las imágenes.|Could not save images.|Não foi possível salvar as imagens.|Bilder konnten nicht gespeichert werden.|无法保存图片。|Не удалось сохранить изображения.
La acción continúa en las siguientes imágenes. Al guardar, elige dónde crear la carpeta de la mano.|The action continues across several images. Choose where to save the hand folder.|A ação continua nas imagens seguintes. Escolha onde criar a pasta da mão.|Die Aktion geht auf weiteren Bildern weiter. Wähle den Speicherort für den Handordner.|后续动作见下一张图。保存时选择牌局文件夹的位置。|Раздача продолжается на следующих изображениях. При сохранении выберите место для папки.
Incluye tus cartas, todas las acciones y el resultado. Los nombres permanecen ocultos.|Includes your cards, every action and the result. Names remain hidden.|Inclui suas cartas, todas as ações e o resultado. Os nomes ficam ocultos.|Enthält deine Karten, alle Aktionen und das Ergebnis. Namen bleiben verborgen.|包含你的手牌、所有行动和结果。姓名保持隐藏。|Включает ваши карты, все действия и результат. Имена скрыты.
No se pudo mostrar el archivo guardado.|Could not show the saved file.|Não foi possível mostrar o arquivo salvo.|Gespeicherte Datei konnte nicht angezeigt werden.|无法显示已保存的文件。|Не удалось показать сохранённый файл.
Tu stack|Your stack|Seu stack|Dein Stack|你的筹码|Ваш стек
fichas|chips|fichas|Chips|筹码|фишек
Abres la acción|First to act|Você age primeiro|Du bist zuerst dran|你先行动|Ваш ход первым
Bote actual|Current pot|Pote atual|Aktueller Pot|当前底池|Текущий банк
Para pagar|To call|Para pagar|Zu zahlen|跟注金额|Для колла
Sin coste|Free option|Sem custo|Kostenlos|可过牌|Бесплатно
Se muestran tus cartas hasta el momento de decidir. Se ocultan los nombres, tu respuesta y el resultado.|Shows your cards up to the decision. Names, your move and the result stay hidden.|Mostra suas cartas até a decisão. Nomes, sua jogada e o resultado ficam ocultos.|Zeigt deine Karten bis zur Entscheidung. Namen, dein Zug und das Ergebnis bleiben verborgen.|显示你做决定时的手牌，隐藏姓名、你的选择和结果。|Видны ваши карты до решения. Имена, ваш ход и результат скрыты.
Guarda el archivo para adjuntarlo o copia la imagen y pégala en tu chat.|Save the file to attach it or copy the image into your chat.|Salve para anexar ou copie a imagem e cole no chat.|Speichere die Datei als Anhang oder kopiere das Bild in den Chat.|保存文件以添加附件，或复制图片粘贴到聊天中。|Сохраните файл для вложения или скопируйте изображение в чат.
Elige la app de destino en el menú de tu dispositivo.|Choose an app in your device’s share menu.|Escolha o app no menu do dispositivo.|Wähle eine App im Teilen-Menü deines Geräts.|在设备的分享菜单中选择应用。|Выберите приложение в меню устройства.
No se pudo reconstruir esta decisión.|Could not reconstruct this decision.|Não foi possível reconstruir esta decisão.|Entscheidung nicht rekonstruierbar.|无法重建此决策。|Не удалось восстановить решение.
No se pudo generar la imagen.|Could not generate the image.|Não foi possível gerar a imagem.|Bild konnte nicht erstellt werden.|无法生成图片。|Не удалось создать изображение.
No se pudo guardar la imagen. Elige una carpeta con permiso de escritura.|Could not save the image. Choose a folder you can write to.|Não foi possível salvar a imagem. Escolha uma pasta gravável.|Bild konnte nicht gespeichert werden. Wähle einen beschreibbaren Ordner.|无法保存图片。请选择可写入的文件夹。|Не удалось сохранить изображение. Выберите папку с правом записи.
Ya hay un PNG con ese nombre y no se reemplazó. Elige otro nombre o escríbelo con .png para reemplazarlo.|A PNG with that name already exists and was not replaced. Choose another name, or type it with .png to replace it.|Já existe um PNG com esse nome e ele não foi substituído. Escolha outro nome ou digite-o com .png para substituí-lo.|Es gibt bereits ein PNG mit diesem Namen; es wurde nicht ersetzt. Wähle einen anderen Namen oder gib ihn mit .png ein, um es zu ersetzen.|已有同名的 PNG，未被替换。请换一个名称，或输入带 .png 的名称来替换它。|PNG с таким именем уже есть и не был заменён. Выберите другое имя или введите его с .png, чтобы заменить.
No se pudo compartir. Prueba con Guardar PNG.|Could not share. Try Save PNG.|Não foi possível compartilhar. Tente Salvar PNG.|Teilen fehlgeschlagen. Versuche PNG speichern.|分享失败。请尝试保存 PNG。|Не удалось поделиться. Сохраните PNG.
No se pudo copiar la imagen. Prueba con Guardar PNG.|Could not copy the image. Try Save PNG.|Não foi possível copiar a imagem. Tente Salvar PNG.|Bild konnte nicht kopiert werden. Versuche PNG speichern.|无法复制图片。请尝试保存 PNG。|Не удалось скопировать изображение. Сохраните PNG.
Otro programa está usando el portapapeles. Vuelve a intentarlo en un momento.|Another program is using the clipboard. Try again in a moment.|Outro programa está usando a área de transferência. Tente novamente em instantes.|Ein anderes Programm verwendet gerade die Zwischenablage. Versuche es gleich noch einmal.|另一个程序正在使用剪贴板。请稍后再试。|Буфер обмена занят другой программой. Повторите попытку через минуту.
En macOS, aiSuited no puede copiar la imagen al portapapeles. Usa Guardar PNG y adjunta el archivo.|On macOS, aiSuited can’t copy the image to the clipboard. Use Save PNG and attach the file.|No macOS, o aiSuited não consegue copiar a imagem para a área de transferência. Use Salvar PNG e anexe o arquivo.|Unter macOS kann aiSuited das Bild nicht in die Zwischenablage kopieren. Nutze PNG speichern und hänge die Datei an.|在 macOS 上，aiSuited 无法把图片复制到剪贴板。请使用“保存 PNG”并附加文件。|В macOS aiSuited не может скопировать изображение в буфер обмена. Сохраните PNG и прикрепите файл.
`);
// «Acerca de aiSuited» y el aviso de versión vieja (acerca.js).
addTranslations(`
Acerca de aiSuited|About aiSuited|Sobre o aiSuited|Über aiSuited|关于 aiSuited|О программе aiSuited
Acerca de {0}|About {0}|Sobre o {0}|Über {0}|关于 {0}|О программе {0}
Versión {0}|Version {0}|Versão {0}|Version {0}|版本 {0}|Версия {0}
del {0}|from {0}|de {0}|vom {0}|发布于 {0}|от {0}
Edición|Edition|Edição|Edition|版本类型|Редакция
Sistema|System|Sistema|System|系统|Система
Commit|Commit|Commit|Commit|提交|Коммит
Sitio web|Website|Site|Website|网站|Сайт
Código fuente|Source code|Código-fonte|Quellcode|源代码|Исходный код
Ver si hay una versión nueva|Check for a new version|Ver se há uma versão nova|Nach neuer Version sehen|查看是否有新版本|Проверить новую версию
aiSuited no se conecta a internet para buscar versiones. Este botón abre la página de descargas en tu navegador.|aiSuited doesn’t go online to look for versions. This button opens the downloads page in your browser.|O aiSuited não se conecta à internet para procurar versões. Este botão abre a página de downloads no seu navegador.|aiSuited geht nicht online, um nach Versionen zu suchen. Diese Schaltfläche öffnet die Downloadseite in deinem Browser.|aiSuited 不会联网查找新版本。此按钮会在你的浏览器中打开下载页面。|aiSuited не выходит в интернет, чтобы искать версии. Эта кнопка откроет страницу загрузок в вашем браузере.
Tu {0} es del {1} ({2}). Puede haber una versión nueva.|Your {0} is from {1} ({2}). There may be a newer version.|Seu {0} é de {1} ({2}). Pode haver uma versão nova.|Dein {0} ist vom {1} ({2}). Es gibt vielleicht eine neuere Version.|你的 {0} 发布于 {1}（{2}）。可能有新版本。|Ваша версия {0} от {1} ({2}). Возможно, есть новая версия.
Ver descargas|See downloads|Ver downloads|Downloads ansehen|查看下载|Открыть загрузки
Ahora no|Not now|Agora não|Nicht jetzt|以后再说|Не сейчас
No se pudo abrir el navegador.|Couldn’t open the browser.|Não foi possível abrir o navegador.|Der Browser konnte nicht geöffnet werden.|无法打开浏览器。|Не удалось открыть браузер.
No se pudo abrir el navegador. Escribe esta dirección en tu navegador: {0}|Couldn’t open the browser. Type this address in your browser: {0}|Não foi possível abrir o navegador. Digite este endereço no seu navegador: {0}|Der Browser konnte nicht geöffnet werden. Gib diese Adresse in deinem Browser ein: {0}|无法打开浏览器。请在浏览器中输入此地址：{0}|Не удалось открыть браузер. Введите этот адрес в браузере: {0}
`);
collectInterfaceText();
chooseLanguage(activeLang);
