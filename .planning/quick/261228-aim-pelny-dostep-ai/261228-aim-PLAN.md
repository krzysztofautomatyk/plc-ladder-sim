# Pełny dostęp AI przez MCP i eksport programu dla AI

Cel użytkownika: AI widzi wszystko, co jest w aplikacji, i może zmieniać wartości startowe oraz sterować symulacją.
Do tego eksport całego programu do pliku, który zrozumie ChatGPT, Claude lub Gemini.

1. Odczyt zaimportowanego projektu S7, wartości symulatora i stanu aplikacji (`engineer`).
2. Test programu S7 na osobnej kopii, w czasie wirtualnym (`engineer`).
3. Osobna rola `operator`: symulacja S7 i drabinki, zapis, wymuszanie, wartości startowe. Każda zmiana z wpisem audytu.
4. Eksport do Markdown: cały program albo jeden blok.
5. Okno pokazuje to, co zmienił klient. Dokumentacja i testy.

Poza zakresem: prawdziwy sterownik, zapis do TIA Portal, włączanie zapisu Modbus.
