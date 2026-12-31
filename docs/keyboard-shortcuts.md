# Skróty klawiszowe

W **Ustawienia → Skróty klawiszowe** kliknij komórkę trybu, a następnie naciśnij kombinację. Backspace usuwa przypisanie, kliknięcie obok przerywa nasłuchiwanie. Esc można przypisać. Delete działa na liście napisów, żeby nie przechwytywać kasowania tekstu. Konflikt jest rozstrzygany tylko w edytowanym trybie.

**Zapisz jako…** tworzy lokalny zestaw z unikalną nazwą. Zatwierdź przyciskiem **OK** w Preferencjach. **Anuluj** odrzuca także nowo nazwane zestawy. Przed zmianą presetu warto zapisać własny układ. **Przywróć domyślne** wybiera Spirit. Ustawienia zachowane w starszej instalacji RS mają pierwszeństwo.

## Źródła przypisań

| Zestaw | Źródło i różnice |
| --- | --- |
| Spirit | Trzy zrzuty Hotkeys z wersji Spirita. F1 odtwarza, F2 zapętla, Esc zatrzymuje, F7 usuwa zaznaczenie. Skróty przesuwania krawędzi o klatkę korzystają z funkcji RS. |
| [Enhanced](https://github.com/Red5goahead/VisualSubSync-Enhanced) | main.dfm, PreferencesFormUnit.pas i akcje w vss-innosetup/jsplugin/general. |
| [Baguette](https://github.com/ChippedW/VisualSubSync_Baguette) | main.dfm, PreferencesFormUnit.pas i jsplugin/general. Porównano z czterema zrzutami zakładki Hotkeys. Add sharp pozostaje bez przypisania. Split line to Ctrl+E, a Fix typos to Ctrl+H. |
| [Grecki VSS 2.0.0.5](https://sourceforge.net/projects/visualsubsync-2-x-x-x/files/VisualSubSync%202.0.0.5/) | Zasób formularza TMainForm i skrypty wydania portable. Delete dopasowuje napisy do zmiany sceny. RS nie ma okna sugestii sieciowych, więc Ctrl+X pozostaje dostępne do wycinania. |

W trybie Timing działają F1, F4, Esc i Ctrl+S/Z/Y. W greckim wydaniu przyjęliśmy ten sam zestaw co w pozostałych wersjach. Nie udało się potwierdzić jego inicjalizacji w kodzie greckiej wersji. Tryb Edit zachowuje domyślne przypisania RS. Ctrl+N i Ctrl+O to także polecenia menu Plik. Na macOS obowiązują systemowe wyjątki dla Command.

W Enhanced, Baguette i VSS 2 skróty Ctrl+Shift+F/B przesuwają próbki wykresu od kursora o jeden krok w pamięci. Plik audio pozostaje bez zmian. W Enhanced i greckim VSS 2 skrót Ctrl+À dla ITASA zależy od układu klawiatury. Zestawy skrótów nie zmieniają języka ani listy aktywnych wtyczek. Jeśli akcja JS jest niedostępna, sprawdź jej wtyczkę w Preferencjach.

Lista obejmuje funkcje obsługiwane w RS. Brakuje m.in. narzędzi Text Pipe, okna sugestii sieciowych, oddzielnego okna wideo i pełnej kontroli gramatycznej z dawnych wydań.

## Dodatkowe polecenia Baguette

W grupie Synchronizacja można przypisać klawisze do przesuwania bieżącego i kolejnych napisów o ±10, ±50, ±100 lub ±200 ms oraz do kursora. W trybie wyrównywania do klatek wynik zależy od FPS. Zbyt mały odstęp od poprzedniego napisu zatrzyma operację. Poprzedni napis pozostanie bez zmian. Cofnij przywraca całą przesuniętą grupę.

Przejścia do poprzedniej i następnej strefy ciszy korzystają z progu amplitudy wykresu RS. Nie stosują osobnego progu czasu trwania z Baguette. Można również przypisać przełącznik ochrony przed nakładaniem napisów przy przeciąganiu.
