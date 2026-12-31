# VisualSubSync Dark

Autor portu Rust: **gru123** · Współpraca przy kodzie: [OpenAI Codex](https://github.com/codex)

Pierwszy etap portu [VisualSubSync](https://github.com/Red5goahead/VisualSubSync-Enhanced) do Rusta. Interfejs po polsku korzysta z [GPUI Kit 1.0.0](https://github.com/longbridge/gpui-kit) z GPUI 0.3.0. Domyślnie działa w ciemnym motywie.

## Menu i belka odtwarzania

Menu jest widoczne na pasku tytułowym. Gdy brakuje miejsca, rozwiń je przyciskiem **☰**. Sam **Alt** lub **F10** otwiera menu **Plik**. Strzałki zmieniają pozycję lub menu, **Enter** zatwierdza, a **Esc** zamyka menu. Kropka **•** obok nazwy projektu lub pliku oznacza niezapisane zmiany. Numer kompilacji znajdziesz w **Pomoc → O programie**. **Plik → Zapisz jako…** (domyślnie Ctrl+S) zapisuje napisy. **Plik → Lista dialogowa dla lektora…** otwiera eksport DOCX dla ASS.

Pod falą znajdziesz poprzedni napis, odtwarzanie bieżącego napisu, stop i następny napis. Przyciski **− / ↔ / +** zmieniają zakres czasu. Kliknij **↔**, aby wrócić do zakresu automatycznego. W menu **Widok** możesz też powiększyć sam bieżący napis. Zielona grupa **↕− / % / ↕+** pod falą zmienia wyłącznie wysokość przebiegu.

## Podgląd filmu

Po otwarciu filmu panel po prawej stronie wykresu pokazuje klatkę z początku napisu.
Po przesunięciu końca napisu zobaczysz ostatnią klatkę przed jego zniknięciem.
Przesunięcie suwaka ustawia podgląd na środku widocznego odcinka.
**Odsłuch** lub **F1** odtwarza fragment z wybraną ścieżką. **Esc** wstrzymuje lub wznawia odtwarzanie.
Przycisk **Ukryj film** oddaje całą szerokość wykresowi.
### Windows x64 i libmpv

Rozpakuj całą paczkę. Pliki `vss-dark.exe`, `libmpv-2.dll` oraz `vulkan-1.dll` muszą być obok siebie.
Na Windows wbudowany [libmpv](https://github.com/mpv-player/mpv) odtwarza obraz i wybraną ścieżkę audio ze wspólnym zegarem. Wykorzystuje D3D11, gpu-next, automatyczny dobór dekodera i mapowanie tonów do SDR (BT.709/sRGB). Rezultat dla HDR i Dolby Vision zależy od profilu materiału, dekodera i sterownika. Nie wszystkie profile i warstwy DV są obsługiwane.

Podgląd korzysta z lokalnej kopii tymczasowej zatwierdzonych napisów, po odjęciu TC programu. Napisy ASS są renderowane przez libass. Dostępność czcionek wpływa na wygląd.
Jeśli libmpv nie uruchomi się, aplikacja zgłosi problem i wróci do podglądu FFmpeg 640 × 360 oraz oddzielnego dźwięku ffplay. Ten tryb wymaga filtra `ass` w FFmpeg i może mieć różnicę czasu startu. FFmpeg i ffprobe pozostają potrzebne do analizy mediów i generowania wykresu.

Paczka zawiera [loader Vulkan x64 firmy LunarG](https://vulkan.lunarg.com/sdk/home) wraz z licencją VulkanRT-License.txt. Biblioteka Windows pochodzi z [mpv-winbuild-cmake, wersja 20261210](https://github.com/shinchiro/mpv-winbuild-cmake/releases/tag/20261210). Kompilacja x64 oparta na [źródłach mpv](https://github.com/mpv-player/mpv/tree/afd386480c). Zobacz [licencje mpv](https://github.com/mpv-player/mpv/blob/afd386480c/Copyright) i [skrypty budowania wraz z zależnościami](https://github.com/shinchiro/mpv-winbuild-cmake).

Do obliczeń czasów SRT i odstępów między klatkami program używa ułamków FPS,
w tym 24000/1001 i 30000/1001. Wyświetlana wartość jest zaokrąglona.
Przy zmiennym klatkażu program używa średniej.

## Uruchomienie

Zainstaluj aktualny stabilny Rust z Cargo. Do odsłuchu plików audio i w trybie awaryjnym potrzebny jest program `ffplay` z pakietu FFmpeg w PATH. Zwykły WAV PCM lub float działa bez dekodera zewnętrznego. Dla filmów, plików skompresowanych, dużych WAV i kanału centralnego wymagane są `ffmpeg` i `ffprobe` w PATH.

Na Windows użyj toolchainu MSVC z Visual Studio Build Tools, C++ i Windows SDK. Na Linuksie potrzebujesz sesji graficznej z obsługą Vulkan i bibliotek deweloperskich GPUI. Na Debianie typowe zależności można zainstalować poleceniem

```sh
sudo apt install build-essential pkg-config libfontconfig1-dev libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libxcb1-dev libx11-xcb-dev libvulkan1 xdg-desktop-portal ffmpeg
```

W katalogu z Cargo.toml uruchom

```sh
cargo run --locked
```

Do codziennej pracy użyj `cargo build --release --locked`. Plik wynikowy znajdziesz w target/release jako vss-dark lub vss-dark.exe.

### Eksperymentalne kompilacje Linux i macOS

**Actions → Linux and macOS preview → Run workflow** uruchamia dwa niezależne
zadania dla Linux x64 oraz macOS Apple Silicon. Archiwum tar.gz zawiera
program konsolowy z interfejsem graficznym, licencję i instrukcję. Nie zawiera
FFmpeg, Pythona ani modeli. Na komputerze docelowym udostępnij w PATH
`ffmpeg`, `ffprobe` i `ffplay`. Uruchom z terminala przez `./vss-dark`.
Pakiet macOS jest eksperymentalny, z podpisem ad hoc, bez notaryzacji.
Zwykły push nie uruchamia kosztownych kompilacji.

### Lokalne aktualizacje w Windows

Przy pierwszej kompilacji skopiuj z rozpakowanej paczki Windows pliki `libmpv-2.dll` i `vulkan-1.dll` do `target\release` obok pliku EXE. Zachowaj katalog `target` między kompilacjami, aby Cargo mogło ponownie wykorzystać zależności.

Po zamknięciu programu w aktualnej kopii gałęzi main wykonaj w PowerShellu

```powershell
git pull --ff-only
if ($LASTEXITCODE -eq 0) {
    cargo build --release --locked --bin vss-dark
    if ($LASTEXITCODE -eq 0) { .\target\release\vss-dark.exe }
}
```

Gotową paczkę na ważniejsze wydania budujemy ręcznie przez **Actions → Windows x64 → Run workflow**. Sam push nie uruchamia kompilacji.

## WebVTT i TTML

Pliki `.vtt`, `.webvtt`, `.ttml`, `.dfxp`, `.imsc` i `.xml` (TTML) można otwierać jako tłumaczenie lub oryginał. W **Plik → Zapisz jako…** podaj rozszerzenie docelowe. Kolumna **Actor** korzysta ze znacznika `<v Nazwa>` w WebVTT i metadanych `ttm:agent` w TTML. Własny projekt nie jest wymagany.

Eksport zapisuje tekst UTF-8, czasy w milisekundach, podziały wierszy oraz podstawowe wyróżnienia. Obsługa IMSC dotyczy tekstu, bez walidacji zgodności emisyjnej. Pliki z dodatkowymi stylami, regionami lub metadanymi mogą wymagać zapisu uproszczonej kopii pod inną nazwą. Program nie importuje obrazów ani sekwencyjnych kontenerów TTML.

## Lista dialogowa dla lektora (ASS → DOCX)

1. Otwórz tłumaczenie ASS. Kliknij lewym przyciskiem czas w kolumnie **Początek** przy pierwszej kwestii nowej sceny. Niebieskie tło oznacza podział przed tą kwestią. Kolejne kliknięcie usuwa podział. Działa też **Cofnij**.
2. Zapisz ASS, żeby zachować znaczniki. VSS używa wartości `VSS:scene` w polu `Effect`. Gdy pole jest zajęte lub go brakuje, program zachowuje efekt i dodaje niewidoczny komentarz `{VSS:scene}` na początku tekstu ASS. Automatyczne cięcia na wykresie są niezależne od tych znaczników.
3. Wybierz **Plik → Lista dialogowa dla lektora… (DOCX)**. Uzupełnij tytuł, dane tłumacza i stopkę. Zakładki **Pauzy**, **Wygląd** i **Plansze** pozwalają dostosować podział wypowiedzi, znaczniki, czcionkę, wcięcia i kolory. Na karcie **Plansze** kliknij próbkę w jednej z dwóch palet. Przykładowy napis pokazuje wybrane tło, a znak ✓ wskazuje aktywny kolor. Przy starszych plikach możesz włączyć **Stare ASS • puste napisy jako sceny**. Domyślnie puste kwestie bez znacznika są pomijane.
4. Kliknij **Eksportuj DOCX…**. Dokument powstaje z bieżącego tłumaczenia, razem z edytowaną kwestią. Używa czasów z pliku ASS z przywróconym TC programu. Eksport nie zapisuje zmian w samym ASS.

Po udanym eksporcie VSS zapisuje ustawienia w pliku `dialogue_export.json` w katalogu użytkownika VisualSubSync-RS. Nazwy pól są angielskie. Domyślne oznaczenia plansz to `CARD`, `TITLE` i `FN`.

## Wyszukiwanie i zamiana

**Ctrl+F** otwiera okno Find. Wyniki aktualizują się podczas pisania. **Enter** lub **F3** przechodzi do następnego trafienia. Opcja **Tylko pasujące napisy** ogranicza listę do wyników. Możesz kliknąć napis i poprawić go bez zamykania Find. Zamknięcie okna przywraca pełną listę.

### Ulubione

1. Wpisz szukany tekst i opcjonalnie tekst zamiany. Ustaw opcje wyszukiwania.
2. W wierszu **Ulubione** kliknij **Zapisz…** i nadaj wyszukiwaniu nazwę. Użycie istniejącej nazwy aktualizuje wpis.
3. Wybierz wpis z listy ★, aby przywrócić oba pola i wszystkie pięć opcji. Program od razu pokaże wyniki. Dopiero kliknięcie przycisku zamiany zmieni napisy.

Ulubione są zapisywane lokalnie w ustawieniach programu i dostępne we wszystkich projektach. Aby usunąć wpis, wybierz go i kliknij **Usuń**.

### Wyrażenia regularne (regex)

Zaznacz **Wyrażenie regularne** i wpisz wzorzec bez otaczających ukośników. Program używa [składni Rust regex](https://docs.rs/regex/latest/regex/#syntax). Przeszukuje tekst każdego napisu oddzielnie, także tagi. Domyślnie pomija wielkość liter. Włącz **Wielkość liter**, gdy chcesz rozróżniać małe i wielkie litery.

| Wzorzec | Co znajduje |
| --- | --- |
| `\d+` | Ciąg cyfr |
| `[ \t]{2,}` | Co najmniej dwie spacje lub tabulatory, bez podziałów wierszy |
| `\n` | Podział wiersza w obrębie napisu |
| `(?-i)^\p{Ll}` | Małą literę na początku napisu, również polską lub szwedzką |
| `,$` | Przecinek na końcu napisu |
| `\[[^\]\n]*\]` | Nawiasy kwadratowe z zawartością w jednym wierszu |
| `\([^()\n]*\)` | Nawiasy okrągłe bez zagnieżdżeń wraz z zawartością |
| `\{[^{}\n]*\}` | Blok w nawiasach klamrowych, np. tag ASS |
| `(?m)^[-‐‑–—−][ \t]*` | Myślnik lub minus na początku każdego wiersza i odstęp po nim |
| `(?i)\bhello\b` | Całe słowo „hello” niezależnie od wielkości liter |

Żeby znaleźć zarówno trzy kropki, jak i pojedynczy znak wielokropka, wpisz `\.{3}|…`. Operator `|` oznacza „lub”.

W polu **Zamień na** używaj `$1`, `$2` lub `${nazwa}` dla grup nazwanych. Przykładowo wzorzec `(\w+), (\w+)` i zamiana `$2 $1` zmienią „Kowalski, Jan” na „Jan Kowalski”. Zapis `$$` wstawia dosłowny dolar. Puste pole zamiany usuwa dopasowany fragment. Sekwencja `\n` w polu zamiany pozostaje dosłownym tekstem.

Silnik nie obsługuje lookahead (`(?=…)`, `(?!…)`), lookbehind (`(?<=…)`, `(?<!…)`) ani odwołań wstecznych we wzorcu (`\1`, `\2`).

## Organizacja pracy

- **Plik** obsługuje obie ścieżki odniesienia. Menu **Sceny** pojawia się po otwarciu filmu. **Ustawienia → Ramki napisów** określają kolory obwódek.
- Niebieska grupa nad wykresem steruje źródłem audio i filtrem. Zielona grupa pod falą zmienia wysokość przebiegu, pozostawiając głośność bez zmian. Najedź na przycisk, aby zobaczyć podpowiedź.
- Kliknij prawym przyciskiem nagłówek tabeli, aby ukryć lub przywrócić kolumny. Co najmniej jedna kolumna pozostaje widoczna. Widoczność jest zapamiętywana. Kolumny oryginałów i AKTOR wymagają odpowiednich plików.
- **Ustawienia → Czas klatkowy** przełącza listę, pola Od i Do, TC programu, oś i odtwarzacz na HH:MM:SS:FF po odczytaniu FPS. Klatki liczymy od zera. Dla 25 fps ostatnia klatka sekundy to 24. Przy 24000/1001 i 30000/1001 program stosuje numerację non-drop-frame. Przy zmiennym FPS jest to przybliżenie oparte na FPS ścieżki. Przełączenie widoku zachowuje oryginalną precyzję czasów i format zapisu pliku.
- **Ustawienia → Skróty klawiszowe** pozwalają zmienić, wyczyścić lub zresetować przypisania. Wybierz pole i naciśnij kombinację z Ctrl lub Alt albo klawisz funkcyjny. Możesz też przypisać Esc. Tryby Normal, Timing i Edit mają osobne przypisania. Skróty opisane dalej są domyślne.
- W panelu **Audio → Diaryzacja** wiersze z dowolnym fragmentem wypowiedzi wybranego głosu przyjmują jego kolor, nawet gdy AKTOR jest pusty lub ręcznie zmieniony. **‹ Kwestia** i **Kwestia ›** przenoszą zaznaczenie do kolejnych takich napisów z zawijaniem na końcu. Naciśnij F1, żeby odsłuchać zaznaczony napis. Podkreślenia na wykresie są widoczne także po zamknięciu panelu.

## Preferencje wykresu i synchronizacji

Kliknij ⚙ obok zegara pod falą. Ustawienia zatwierdź przyciskiem **OK**.

- **Wykres falowy** pozwala ukryć podpisy bez usuwania ramek, pokazać tagi formatowania, wyłączyć tor VO, zamienić miejscami Text i VO oraz wybrać VO#2. Gdy wybrany oryginał jest niedostępny, program użyje drugiego. Bez toru VO tekst tłumaczenia jest na górze.
- **Czcionki** pozwalają ustawić rozmiar tekstu na fali od 10 do 32 px.
- **Mysz** umożliwia odwrócenie kierunku rolki, przyciąganie przeciąganych granic do widocznych zmian scen w promieniu 6 px i ochronę przed nakładaniem napisów. Ochrona ma pierwszeństwo przed przyciąganiem.
- **Napisy** określają minimalną przerwę w ms przy wstawianiu z listy i przy przeciąganiu z włączoną ochroną. Wartość 0 pozwala na styk napisów. Krótsze przerwy program wyróżnia w kolumnach Gap. Zmiana progu nie przesuwa istniejących napisów.
- **Sprawdzanie błędów** pozwala ustawić maksymalne WPM. Wartość 0 wyłącza dodatkowe ostrzeżenie.

## Ustawienia i kopie

W menu **Ustawienia → Układ paneli od góry** wybierz kolejność trzech paneli. Film i wykres tworzą jeden panel. Szerokość podglądu dopasowuje się do proporcji filmu. Dwuklik w separator przywraca automatyczne dopasowanie po ręcznej zmianie. Wysokości zmienisz, przeciągając separatory. Przeciągany nagłówek kolumny zmienia tło. Strzałka i zielona krawędź wskazują miejsce docelowe.

Domyślnie autozapis jest wyłączony. W menu **Ustawienia → Autozapis i kopie** wybierz interwał 1, 2, 5, 10, 15 lub 30 minut albo włącz kopiowanie przed odtwarzaniem. VSS zapisuje zmienione tłumaczenie razem z poprawnym szkicem edytowanego napisu do osobnego pliku obok dokumentu, np. `film.ass.autosave.ass`. Nowe tłumaczenia bez własnej ścieżki trafiają do `%LOCALAPPDATA%\VisualSubSync-RS\Recovery`. Otwórz kopię przez **Plik → Otwórz tłumaczenie**, a potem wybierz **Zapisz jako**. Przy ręcznym nadpisaniu pliku poprzednia wersja trafia do `.bak`, o ile opcja kopii jest włączona. Autozapis pomija niepoprawne czasy i wstrzymuje się w trakcie pełnoekranowego seansu.

## Odtwarzanie całego filmu

W Windows z libmpv otwórz film i wybierz ścieżkę audio. **F11** uruchamia pełny ekran od początku z aktualnym tłumaczeniem. Kliknij pasek lub przeciągnij suwak i zwolnij go, aby przejść do wybranego czasu. Przewijanie podczas pauzy zachowuje pauzę. **Stop** zatrzymuje film na początku. Przycisk **Odtwórz / Pauza** lub **Spacja** wstrzymuje i wznawia odtwarzanie. **← / →** przeskakują o 10 sekund. **Home** wraca na początek. **Esc** lub **F11** przywraca edytor. W trybie awaryjnym FFmpeg pełny ekran jest niedostępny.

## Pierwsza synchronizacja

1. Otwórz plik napisów SRT, a potem odpowiadający mu plik audio lub wideo. Otwarcie innego pliku napisów zachowuje wybrany film i ścieżkę audio.
2. Wybierz napis i naciśnij F1, aby sprawdzić, czy tekst pojawia się w chwili rozpoczęcia wypowiedzi.
3. Kliknij ramkę na wykresie, aby wybrać napis. Przeciągnij krawędź lewym przyciskiem, aby zmienić czas. Przycisk „Do napisu” przywraca widok wybranego wiersza. Dokładne wartości wpiszesz w polach Od i Do w formacie GG:MM:SS,mmm.
4. Zmień tekst i naciśnij Ctrl+Enter. Przejście do innego wiersza też zatwierdza tekst. Zapisz jako… zapisuje cały dokument w UTF-8 z numeracją od 1.

Pomarańczowa wartość w kolumnie Zn./s oznacza ponad 17 znaków na sekundę. Koralowy czas początku sygnalizuje nakładanie się z poprzednim wierszem. Kliknij wiersz prawym przyciskiem, aby wybrać **Dodaj napis przed** lub **Dodaj napis za**. Polecenie **Edycja → Dodaj napis za bieżącym** wstawia napis po zaznaczonym. Nowy napis zajmuje do dwóch sekund wolnego czasu. Jeśli nie ma miejsca, program wyświetla komunikat i pozostawia sąsiednie napisy bez zmian. Program zachowuje kolejność wierszy. Cofnij przywraca najpierw niezastosowaną edycję, potem do 30 zmian dokumentu.

| Klawisze | Działanie |
| --- | --- |
| Ctrl+O / Ctrl+S | Otwórz SRT lub ASS / Zapisz jako |
| Ctrl+Enter | Zatwierdź napis |
| Alt+Z | Cofnij zmianę |
| Alt+Insert | Dodaj napis za bieżącym |
| Ctrl+↑ / Ctrl+↓ | Poprzedni / następny napis |
| F1 / Esc | Odtwórz / pauza lub wznowienie |
| F5 / F6 | Odtwórz poprzedni / następny napis |
| Alt+A / Ctrl+W | Podziel przy kursorze / dodaj napis z zaznaczenia na fali |
| Ctrl+J / Ctrl+K | Przesuń początek o jedną klatkę wstecz / naprzód |
| Ctrl+Shift+J / Ctrl+Shift+K | Przesuń koniec o jedną klatkę wstecz / naprzód |
| F7 / F8 | Przesuń o −5 / +5 klatek |

## Folder modeli i dodatków

Przy pierwszym użyciu funkcji AI wybierz miejsce na modele i środowiska
Pythona. Na Windowsie, Linuksie i macOS okno pokazuje wolne miejsce na wybranym dysku.
Wskaż prywatny folder z prawem zapisu. Program dopisze
`VisualSubSync-RS` i pokaże pełną ścieżkę przed zatwierdzeniem.
Anulowanie przerywa uruchomienie. Domyślna lokalizacja to
`%LOCALAPPDATA%\VisualSubSync-RS`. W tej instrukcji wybrany folder
oznaczamy jako `<dodatki>`.

W **Preferences → General → Models and add-ons folder** można zmienić wybór.
Potwierdzenie w oknie folderu zapisuje ustawienie niezależnie od pozostałych
preferencji. Pierwszy wybór działa od razu. Kolejna zmiana obowiązuje po
restarcie. Stare pliki pozostają na miejscu, więc zmiana dysku sama nie
zwalnia miejsca. Nie przenoś ręcznie środowisk Pythona z bezwzględnymi
ścieżkami. Brakujące składniki program zainstaluje przy kolejnym użyciu.
Poprzednie wyniki separacji pozostają w pamięci podręcznej poprzedniego folderu.

Wspólna lokalizacja obejmuje Whisper, Silero VAD, VoxRex, RoFormer, diaryzację,
test głosu, instalowany przez VSS interpreter i biblioteki, pamięć podręczną
modeli Hugging Face oraz duże pliki robocze analizy. Modele z dotychczasowej
zewnętrznej pamięci Hugging Face mogą wymagać ponownego pobrania.
Token Hugging Face, profile głosowe, ustawienia i wtyczki pozostają w
dotychczasowych lokalizacjach. Zmienne środowiskowe dotyczą tylko procesów VSS.

## RoFormer w transkrypcji

**Narzędzia → Oddziel mowę (wolno)…** działa też bez transkrypcji. Wybierz oryginalną ścieżkę i zakres. Gdy program znajdzie pasujący wynik, przycisk **Użyj gotowej ścieżki** pozwoli pominąć obliczenia. Po zakończeniu oczyszczone audio jest dostępne na wykresie, w odsłuchu i do analizy głosów. Przy częściowej separacji poza wybranym zakresem słychać oryginał.

Przy pierwszym uruchomieniu STT z RoFormerem program pobiera [stems.cpp z Vulkanem](https://github.com/betweentwomidnights/stems.cpp/releases/tag/v0.1.10) i [model Kim F32](https://huggingface.co/thepatch/mel-band-roformer-kim-GGUF) do `<dodatki>\RoFormer` (łącznie ok. 930 MB). Sprawdza SHA-256 pobranych plików. Wymaga Pythona 3.11+ jak Whisper. Nadal można używać własnej instalacji w folderze `RoFormer` obok programu z modelem w podfolderze `models`.

W **Mowa na tekst** wybierz ścieżkę audio. Możesz wskazać gotową ścieżkę RoFormer (ponowna separacja jest wtedy zablokowana) albo zaznaczyć **Oddziel mowę od tła (wolne)** dla oryginalnego nagrania. Program najpierw sprawdzi zapisane wyniki dla tego pliku, ścieżki i kanałów. Dopiero gdy brakuje odpowiedniego wyniku, uruchomi RoFormer. Separacja działa niezależnie od języka. Oczyszczony dźwięk trafia do Whispera, VAD i opcjonalnej diaryzacji. Po udanym STT menu **Audio** nad falą pozwala przełączać odsłuch, wykres i analizę mówców między oryginałem a ostatnim wynikiem separacji. Film pozostaje ten sam.

Po pierwszej udanej separacji okno STT szacuje czas pracy RoFormera na podstawie ostatniego pomiaru i długości wybranego materiału. Podczas separacji program aktualizuje pozostały czas na podstawie postępu. Szacunek nie obejmuje pobierania, konwersji audio ani transkrypcji.

Program dzieli wejście na odcinki po 120 s i ustawia `--overlap 0`. Przy transkrypcji fragmentu wykorzystuje gotową pełną separację lub zapisaną separację obejmującą cały wybrany zakres, jeśli jest dostępna. W przeciwnym razie podmienia tylko dźwięk zaznaczenia. Pliki FLAC w `<dodatki>\RoFormer\cache` można usunąć po zamknięciu programu. Każde nowe zaznaczenie bez pełnej separacji może utworzyć kolejny plik długości filmu.

## Eksperymentalne dopasowanie słów po szwedzku

W **Mowa na tekst** wyszukaj szwedzki (`sv`) i zaznacz **Doprecyzuj czasy słów** (VoxRex FP32, 1,26 GB). Przy automatycznym wykrywaniu języka, innych językach i modelach angielskich `.en` opcja jest ukryta, a program nie pobiera ani nie uruchamia VoxRex. Po powrocie do szwedzkiego poprzedni wybór wraca. Przed rozpoczęciem zadania VSS sprawdza NumPy i DirectML. Jeśli ich brakuje, automatycznie przygotowuje osobne środowisko w `<dodatki>\voxrex-env` (Windows x64, wymagany internet). Po rozpoznaniu przez Whisper program dopasowuje słowa do dźwięku przed podziałem napisów. Diaryzację włącza się osobno.

Model jest pobierany przy pierwszym użyciu. Jeśli masz już plik `voxrex-fp32.onnx` z testu konsolowego, skopiuj go do `<dodatki>\Whisper`. Program sprawdzi sumę SHA-256.

## Film, ścieżki i układ okna

1. Kliknij **Plik → Otwórz film lub audio** i wskaż MKV lub MP4. Przy jednej ścieżce jej analiza rozpocznie się automatycznie. Przy wielu użyj **Wybierz audio** nad wykresem. Po analizie zmienisz ścieżkę w tym samym menu. Numer, język, kodek, liczba kanałów i tytuł pomagają odróżnić wersje. Odsłuch i wykres korzystają z tej samej ścieżki.
2. **Plik → Napisy z filmu** pokazuje dostępne ścieżki. Wybierz wersję językową i edytuj ją bez tworzenia pośredniego pliku. ASS pozostaje ASS, SSA jest konwertowane na ASS. Napisy SubRip, WebVTT i MP4 mov_text trafiają do SRT, co może zmienić formatowanie. Obrazkowe PGS i VobSub wymagają OCR i są niedostępne. Użyj **Zapisz jako…**, by zapisać osobny plik. Film pozostaje bez zmian.
3. Przeciągaj poziome separatory po obu stronach tabeli, żeby zmienić wysokość przebiegu, tabeli i edytora.

## Synchronizacja spacją

W **Preferencje → Tryb pracy** wybierz **Timing** i działanie spacji. Domyślnie funkcja jest wyłączona. Kliknij listę napisów lub falę, uruchom odtwarzanie i trzymaj spację od początku do końca kwestii. **Esc** przed puszczeniem spacji anuluje pomiar.

- **Twórz nowy napis** wstawia napis z domyślnym tekstem. Naciśnięcia trwające 400 ms lub krócej są ignorowane.
- **Zmień czas bieżącego napisu** zachowuje tekst i aktora, po czym zaznacza kolejny napis. Na końcu listy pozostaje przy ostatnim.

Oba tryby respektują minimalną przerwę. Jeśli brakuje miejsca, program pozostawia czasy bez zmian. Każdy udany pomiar można cofnąć przez **Ctrl+Z**.

## Tłumaczenie i oryginały

- **VO i VO#2** w edytorze są tylko do odczytu. Zaznacz fragment myszą albo użyj **Ctrl+A** w wybranym polu i skopiuj przez **Ctrl+C**. Aby użyć go w tłumaczeniu, kliknij pole tekstu tłumaczenia i naciśnij **Ctrl+V**.

- **Plik → Otwórz tłumaczenie** otwiera edytowany plik SRT lub ASS. **Plik** umożliwia wczytanie dwóch dodatkowych plików do podglądu. Teksty są dopasowane według nakładających się czasów, więc liczba wierszy może być różna. Wszystkie pliki powinny mieć wspólny kod początkowy.
- **Plik → Nowe tłumaczenie z oryginału…** rozpoczyna nową pracę z pustym tekstem i czasami oryginału. Przy pustym projekcie ten sam efekt daje wczytanie pierwszego oryginału. W ASS pozostają style i dane aktorów. Zapis dotyczy tylko tłumaczenia.
- Wpisz np. `10:00:00` lub `01:00:00,000` w **Plik → Nowy projekt… → TC programu** i kliknij **Ustaw TC**. Najlepiej zrobić to przed otwarciem napisów. Lista, wykres i odtwarzacz używają czasu od początku filmu. Przy zapisie program dodaje TC z powrotem. Nie można ustawić TC późniejszego niż pierwszy napis tłumaczenia.
- Przeciągnij nagłówek, aby przenieść kolumnę, lub jego prawą krawędź, aby zmienić szerokość. Program zapamiętuje szerokości i kolejność kolumn po zakończeniu przeciągania. Menu pod prawym przyciskiem na nagłówku pozwala przywrócić domyślny układ bez zmiany widoczności kolumn. Kolumna **Słowa/min** pomija znaczniki formatowania i samodzielne znaki interpunkcyjne.

## Zmiany scen i odtwarzanie

- Rolka nad wykresem lub miniaturą przesuwa podgląd w lewo i prawo. Przewijanie w dół przechodzi do późniejszego czasu. Przycisk **Do napisu** przywraca śledzenie zaznaczenia.
- Podczas analizy dźwięku i wykrywania scen dolny pasek pokazuje postęp i czas pracy. Gdy długość materiału jest nieznana, pokazuje przetworzone sekundy. Po zakończeniu pojawia się podsumowanie.
- W menu **Sceny** wybierz **Wykryj sceny • CPU** lub **Wykryj sceny • Vulkan**. Obie opcje pozostają dostępne również po wczytaniu pliku `.scenes`. Vulkan wymaga obsługi Vulkan Video przez FFmpeg, sterownik i kartę dla danego kodeka. W razie błędu wybierz CPU. Błąd lub anulowanie zachowuje poprzednie wyniki.
- **Anuluj sceny** przerywa analizę. Przy prawie zapisu wyniki są przechowywane obok filmu w pliku `.scenes`. Przy następnym otwarciu znaczniki pojawią się automatycznie. Możesz je ukryć bez usuwania pliku.
- Biała kreska wskazuje czas z libmpv. Przy odtwarzaniu przez ffplay pokazuje przybliżony czas od startu procesu. Separator między wykresem i filmem można przesuwać w poziomie. Podczas wybierania napisów z filmu program chowa natywny obraz, żeby nie zasłaniał menu.

## Edycja ASS

Aby globalnie zmienić nazwę aktora, zaznacz wiersz z dotychczasową nazwą, wpisz nową w polu aktora i od razu kliknij **Zmień wszędzie**. Zmiana dotyczy dokładnie pasujących pól aktora w tłumaczeniu. **Edycja → Cofnij zmianę** odwraca całą operację.

W projekcie SRT przypisania aktorów znajdują się w sekcji `[SrtActors]` pliku `.vssprj`. Sam plik SRT zawiera czasy i tekst. Przy pierwszym zapisie SRT z aktorami bez projektu program proponuje zapis projektu. Anulowanie tego kroku pozostawia niezapisane przypisania. Aby odtworzyć aktorów, otwórz projekt.

**Plik → Otwórz tłumaczenie** przyjmuje SRT oraz ASS. Kliknij komórkę **AKTOR** i wpisz nazwę w dolnym polu lub wybierz ją z menu **Aktor**. Skrót **Ctrl+Enter** zatwierdza zmianę. Lista obejmuje nazwy użyte w bieżących dialogach. Pole aktora nie może zawierać przecinka.

W ASS edycja dotyczy wpisów Dialogue. Zachowywane są style, komentarze, warstwy, efekty, marginesy i znaczniki w tekście. Nowy napis dziedziczy parametry poprzedniego wiersza. Twarde łamanie linii `\N` edytuje się klawiszem Enter. Zapis ASS zaokrągla czas do 10 ms i zachowuje co najmniej 10 ms trwania. Plik wymaga sekcji Events z deklaracją Format zakończoną polem Text.

## Czytelność przebiegu

Wybierz tryb przed otwarciem pliku lub zmień go podczas pracy. Zmiana dotyczy wykresu i pozostawia odsłuch pełnej ścieżki.

- **Wszystkie** uwzględnia skrajne wartości ze wszystkich kanałów bez uśredniania do mono.
- **Centralny** pobiera wyłącznie przedni kanał centralny (FC) wybranej ścieżki. Przydaje się przy dialogach w 5.1. Dźwięki zmiksowane z dialogiem w tym samym kanale pozostaną widoczne. Przy braku potwierdzonego FC program zgłasza błąd i zachowuje poprzedni wykres.
- **− / +** zmieniają pionową skalę od 25% do 800%. Wartość 100% odpowiada liniowemu przebiegowi po normalizacji całego nagrania. Jak w oryginalnym VSS wzmocnienie normalizujące stosowane jest dopiero powyżej współczynnika 1,1.

Pliki `.peak` są zapisywane obok filmu, np. `film.mkv.vss-a2-fc-<identyfikator>.peak` dla centralnego kanału drugiej ścieżki. Identyfikator uwzględnia m.in. rozmiar i czas modyfikacji pliku. W folderze tylko do odczytu wykres działa w pamięci. Pliki oryginalnego VSS oraz stary katalog `%LOCALAPPDATA%\VisualSubSync-RS\peaks` pozostają bez zmian.

Puste wpisy SRT z poprawnym czasem są zachowywane. Oznaczenie [pusty] w tabeli służy wyłącznie do podglądu.

## Długie nagrania

Po otwarciu SRT wybierz „Plik → Otwórz film lub audio” i wskaż film (np. MKV lub MP4) albo plik audio. FFmpeg odczytuje wybraną ścieżkę audio w tle. Przebieg pojawia się po zakończeniu analizy. Na dysku nie jest tworzony pośredni WAV. Co 10 ms program zapisuje minimum i maksimum jako dwie liczby 16-bitowe, czyli około 4,3 MB na trzy godziny.

- Dolny pasek pokazuje całość nagrania. Kliknięcie przesuwa górny widok bez edycji napisu.
- Alt+Home i Alt+End przenoszą na początek i koniec. Alt+← i Alt+→ przesuwają widok o 10 sekund.
- Górny wykres służy do ustawiania czasu. Odsłuch dotyczy zaznaczonego napisu.
- Kolumna „Przerwa” podaje odstęp do następnego napisu. Wartość ujemna oznacza nakładanie.

Edycja obsługuje SRT i ASS w UTF-8. Opis wtyczek znajduje się w [dokumentacji JavaScript](jsplugin/README.md).

## Weryfikacja

```sh
cargo test --locked --no-default-features --lib
cargo check --locked
cargo test --locked --features ui-tests --bin vss-dark
```

Testy MKV, MP4 i izolacji kanału 5.1 wymagają FFmpeg i ffprobe. Uruchom je przez `cargo test --locked --no-default-features --lib -- --ignored`.

Opcjonalny test interfejsu używa okna testowego GPUI Kit. Wersja produkcyjna korzysta z domyślnych zasobów Kit, ciemnego motywu oraz komponentów Button, Input i Textarea. Plik Cargo.lock przypina wersje zależności. Po aktualizacji ze starszej wersji katalog compat nie jest już używany.

Autorski kod RS należący do gru123 jest dostępny na [licencji MIT](LICENSE). Wtyczki i inne składniki zewnętrzne zachowują własne licencje.

### Filtr przebiegu falowego

Menu **Filtr** obok wyboru kanałów zmienia tylko wykres. Domyślnie filtr jest wyłączony.
Do dialogów zacznij od **Mowa** (150–5000 Hz). **Telefon** (300–3400 Hz) mocniej
tłumi bas i wysokie tony. **Ogranicz bas** (od 90 Hz) łagodniej usuwa dudnienie.
Filtry działają także z kanałem centralnym. Muzyka w paśmie głosu pozostanie widoczna.
Każdy wariant przy pierwszym użyciu wymaga FFmpeg i ffprobe oraz tworzy osobny plik
`.peak` obok materiału, jeśli katalog umożliwia zapis. Odsłuch pozostaje bez filtracji.

Po filtracji program dopasowuje wysokość wykresu do 99,5. percentyla amplitud
niezerowych odcinków 10 ms w całej ścieżce. Najgłośniejsze szczyty mogą wyjść
poza skalę. Do ich obejrzenia zmniejsz wzmocnienie przyciskiem „−”.
Skala jest przeliczana także przy otwieraniu istniejących plików `.peak`.

### Nawigacja po napisach

Po otwarciu napisów lub kliknięciu listy użyj ↑ i ↓ do zmiany wiersza,
Home i End do przejścia na początek lub koniec oraz PgUp i PgDn do skoku
o liczbę pełnych wierszy w panelu. Suwak po prawej przewija listę bez
zmiany zaznaczenia. W polach edycji klawisze działają na tekst.

### Synchronizacja i kontrola napisów

- Przeciągnij lewym przyciskiem pionową krawędź ramki, aby zmienić początek lub koniec napisu. Esc anuluje ruch. Kursor ↔ wskazuje krawędź. Kliknięcia bez przeciągania nie zmieniają czasu. Menu **Ramki** przełącza kolory naprzemienne i wyróżnienie tylko aktywnego napisu.
- Suwak pod miniaturą przewija wykres. Kliknięcie miniatury ustawia środek podglądu, a **Do napisu** przywraca śledzenie zaznaczenia.
- Gdy ffprobe wykryje FPS filmu, czasy SRT są wyrównywane do najbliższych klatek z dokładnością zapisu do milisekundy. Przy zmiennym FPS używana jest średnia, więc możliwe są odchylenia od rzeczywistych klatek. Krótkie napisy zajmują co najmniej jedną klatkę. ASS zachowuje setne sekundy. Oba formaty zapisują się jako UTF-8 z BOM.
- W tabeli wymowa w nawiasach kwadratowych jest żółta, tekst w okrągłych jasnofioletowy. Tła zn./s oraz czasu stosują dziewięć progów kolorystycznych VSS. Środkowa zieleń oznacza 13–16 zn./s i 2–3 s. Czerwone pola oznaczają ponad 25 zn./s lub mniej niż 0,5 s.

## Mowa • Whisper Vulkan i Whisper CPU

Windows x64 nadal korzysta z Vulkan. Na Linuksie i macOS dodano eksperymentalną
ścieżkę CPU dla x64 i ARM64, z archiwum Whisper.net Runtime 1.9.1 i kontrolą
SHA-256. Wymaga FFmpeg oraz Pythona 3.11 lub 3.12 z venv albo uv w PATH.
Na Linuksie katalog danych to `$XDG_DATA_HOME/VisualSubSync-RS` lub
`~/.local/share/VisualSubSync-RS`, na macOS `~/Library/Application Support/VisualSubSync-RS`.
Zintegrowane instalatory RoFormera i VoxRex nadal wymagają Windows.
Test pracownika Whisper wykonano na Linux x64. Ścieżki macOS i ARM64
oraz działanie całego GUI na tych platformach wymagają testów.

Test integracyjny z syntetyczną mową wymaga FFmpeg z filtrem flite.
Ustaw `VSS_WHISPER_TEST_CACHE` na katalog testowy i uruchom
`python3 speakers/test_runtime.py`. Przy pierwszym użyciu test pobiera
brakujące pliki tiny.en-q5_1, Silero VAD i biblioteki Whisper.

**Podział napisów** działa przy tworzeniu nowych napisów dla całego nagrania i zaznaczenia. Program zapamiętuje wybór.

- **Napisy ekranowe** (domyślnie) zachowują dotychczasowe reguły podziału.
- **Lektor** łączy fragmenty zdania bez limitu 76 znaków i 6 sekund. Z włączoną diaryzacją program dopasowuje granice wypowiedzi do pasków mówców. Krótkie fragmenty poza paskiem mogą dołączyć do sąsiedniej kwestii, gdy wskazuje na to ciągłość zdania. Bez diaryzacji pozostają czasy Whispera z korektą na podstawie dźwięku.

W Windows x64 otwórz film lub audio, wybierz ścieżkę i poczekaj na wykres. Menu **Narzędzia → Mowa na tekst…** otwiera dwa tryby. Analiza korzysta z wybranej ścieżki i ustawienia kanału centralnego. Filtr i wzmocnienie wykresu nie wpływają na rozpoznawanie.

- **Nowe napisy** tworzy SRT z czasów słów. Najpierw zapisz zmiany w otwartym dokumencie. Zastosowanie wyniku otwiera nową listę w edytorze. Pliki źródłowe pozostają na dysku bez zmian.
- **Dopasuj istniejące napisy** zachowuje treść i dane ASS. Dla kwestii w języku nagrania program porównuje słowa w okolicy ±5 s. Przy tłumaczeniach i niepewnym dopasowaniu szuka granic dźwięku przy pauzach do 350 ms od oryginalnego czasu. Muzyka, nakładające się głosy i duże przesunięcia wymagają kontroli. Puste kwestie i uwagi w nawiasach pozostają na miejscu. Zmianę czasów można cofnąć.
- W obu trybach opcja **Rozpoznaj mówców i przypisz aktorów** wykorzystuje pasującą diaryzację lub uruchamia pyannote przed Whisperem. Przy tworzeniu napisów wybierz całe nagranie, pierwsze pięć minut albo zaznaczenie. Korzysta z konfiguracji panelu Diaryzacja. Przy tworzeniu napisów zmiana mówcy rozdziela kwestie. Istniejące wiersze zachowują podział i nadanych aktorów. Aktorzy dla SRT są zapisywani w projekcie. Sprawdź niepewne przypisania w panelu. Jeśli pyannote zgłosi błąd, możesz nadal zastosować sam wynik Whispera.

**PKM na fali → Rozpoznaj mowę w zaznaczeniu…** działa na zaznaczonym odcinku. Obejmij całe napisy lub zaznacz lukę. Wybierz model i język. Opcjonalnie użyj istniejącej diaryzacji albo wyłącz jej ponowne użycie, by pyannote przeanalizował tylko fragment. Nowe identyfikatory lokalne zawierają czas początku zaznaczenia, żeby nie pomylić ich z numeracją całego filmu. Przyjęcie wyniku z mówcami konwertuje SRT na ASS. Zastosowanie zmienia tylko zaznaczone kwestie i można je cofnąć przez Ctrl+Z. Wynik fragmentu nie nadpisuje pliku .speakers filmu.

**Silero VAD** domyślnie pomija ciszę. Model (ok. 0,9 MB) pobiera się automatycznie przy pierwszym użyciu. Jeśli ciche wypowiedzi znikają, spróbuj ponownie bez VAD. Po wykryciu zapętlonej frazy program ponawia rozpoznawanie krótszymi odcinkami. Jeśli powtórzenia pozostają, zachowuje pierwszy wynik i ostrzega w podglądzie.

Wybierz język nagrania (np. sv, en, pl albo auto) i model. Domyślny jest pełny Large-v3 (3,1 GB). **Uruchom** pobiera potrzebne pliki z Hugging Face i NuGet do `<dodatki>\Whisper` i sprawdza SHA-256. Alternatywnie wskaż zaufany model GGML przez **Własny .bin…**, np. z Subtitle Edit. Dźwięk i napisy są przetwarzane lokalnie. Przy analizie całego filmu podgląd obejmuje do 250 pierwszych kwestii. **Zastosuj wynik** wprowadza całość do edytora. Na koniec wybierz **Zapisz jako…**.

Wymagane są FFmpeg, sterownik Vulkan i Visual C++ Redistributable x64. Na Windows x64 Whisper i instalator RoFormera automatycznie pobierają prywatnego Pythona 3.11, jeśli VSS nie znajdzie zgodnego interpretera. Skrypt jest wbudowany w EXE i ładuje whisper.cpp przez biblioteki Whisper.net.Runtime.Vulkan 1.9.1. Sama transkrypcja nie potrzebuje pyannote ani tokena HF. Zapewnij około 230 MB miejsca tymczasowego na godzinę nagrania dla Whispera, dodatkowo miejsce na model. Czas słów jest szacowany.

## Diaryzacja

Funkcja opcjonalna. Do zwykłej edycji napisów Python nie jest potrzebny.
Moduł wykorzystuje pyannote.audio 4.0.3 i adaptację akceleratora DirectML z ASS Actor 2.3.

1. Zaakceptuj warunki [Community-1](https://huggingface.co/pyannote/speaker-diarization-community-1) i przygotuj [token Hugging Face do odczytu](https://huggingface.co/settings/tokens). Wklej go w maskowanym polu w programie.
2. Aby użyć własnego środowiska Pythona, przed uruchomieniem programu ustaw zmienną `VSS_PYTHON` na pełną ścieżkę do interpretera.
3. Na Windows x64 uruchomienie diaryzacji (również z STT) automatycznie przygotuje Pythona i biblioteki. Jeśli logowanie HF jest już zapisane, pomiń konfigurację. Aby zapisać token, wybierz **Audio → Diaryzacja · instalacja i pomoc**, wpisz token i kliknij **Skonfiguruj automatycznie**. VSS sprawdzi istniejące środowisko. W razie potrzeby pobierze uv z PyPI, zweryfikuje SHA-256, zainstaluje prywatny Python 3.11 i pyannote, a potem spróbuje doinstalować DirectML. Potrzeba kilku GB miejsca, dostępu do PyPI, GitHub i HF oraz działających zależności multimedialnych VSS (FFmpeg i biblioteki VC++ x64). Pliki trafią do `%LOCALAPPDATA%\VisualSubSync-RS` (python i diary-env). Token jest przekazywany przez standardowe wejście do biblioteki Hugging Face i zapisywany w jej lokalnym magazynie. VSS nie zmienia systemowego Pythona ani zmiennej PATH.
4. Otwórz film i napisy. Wybierz oryginalną ścieżkę dźwiękową na wykresie. Ustaw wszystkie kanały lub centralny dla odpowiedniego materiału wielokanałowego. Filtry wizualizacji nie wpływają na analizę. W panelu **Audio → Diaryzacja** wybierz zakres **Pierwsze 5 min** lub **Cały film**, a następnie kliknij **Analizuj**. Sama zmiana zakresu zachowuje wyniki poprzedniej analizy. Pierwsze uruchomienie pobiera model. Analiza odbywa się lokalnie i wymaga pamięci na cały dźwięk mono 16 kHz. W katalogu tymczasowym powstaje PCM (około 115 MB na godzinę), usuwany po zakończeniu zadania.
5. W menu **Urządzenie** wybierz sposób analizy. **Auto CPU/GPU** porównuje zgodne warstwy sieci głosowej z CPU i wykorzystuje DirectML, gdy jest co najmniej 10% szybszy. **DirectML** pomija wymóg przyspieszenia, nadal sprawdza poprawność danych. Pozostałe obliczenia wykonuje CPU. W razie problemów spróbuj **Tylko CPU**. Liczba głosów Auto pozwala modelowi oszacować liczbę mówców.
6. Rozwiń listę głosów, żeby zobaczyć imiona i łączny czas mówienia. Wybór z listy odtwarza próbkę, strzałki zmieniają głos bez odsłuchu. **‹ Kwestia** i **Kwestia ›** przechodzą między napisami tego głosu. **▶ Próbka** odtwarza do ośmiu sekund najdłuższej wypowiedzi z wybranej ścieżki. Kolory pod wykresem oznaczają kolejne głosy. Nazwy dotyczą aktualnej analizy. Numery SPEAKER mogą się zmienić między próbą i pełnym filmem. Przed przypisywaniem w całym odcinku wybierz **Cały film** i kliknij **Analizuj**.
7. **Zapisz profil** dodaje potwierdzony profil z minimum 8 s mowy do lokalnej bazy. **Dopasuj profile** ponownie porównuje nienazwane głosy z lokalną bazą. **Profile** pozwala wybrać zapisaną nazwę. **Usuń profil** wymaga powtórnego kliknięcia i usuwa wszystkie próbki tego imienia. Przy wczytywaniu wyników lub po kliknięciu **Analizuj** program podpowiada nazwę dla niezidentyfikowanego głosu przy co najmniej 8 s mowy, podobieństwie kosinusowym ≥ 0,76 i przewadze ≥ 0,10. Procent oznacza podobieństwo. Potwierdź imię odsłuchem.
8. Po analizie program uzupełnia puste pola aktora. Zatwierdzenie nazwy mówcy klawiszem Enter lub opuszczenie pola aktualizuje przypisania z bieżącej analizy. Ręczne poprawki pozostają bez zmian. **Uzupełnij AKTOR** pozwala ponowić przypisanie. Przy pustej liście możesz utworzyć kwestie z pustym tekstem albo przejść do transkrypcji. **Ostrożny** wymaga wyraźnej przewagi, **Zrównoważony** uwzględnia też kontekst, **Agresywny** bierze największe pokrycie. Bursztynowe pola wymagają sprawdzenia. Użyj **Edycja → Cofnij zmianę** przed porównaniem innej polityki, a na końcu **Zapisz jako…**. Wyniki analizy nie zmieniają pliku napisów automatycznie.

Pliki `.speakers` obok filmu zawierają czasy mowy i wektory głosowe. **Profile → Otwórz próbę** lub **Profile → Otwórz wynik** odczytuje je bez uruchamiania modelu przy tym samym wyborze ścieżki, kanałów i liczby mówców. Profile zapisane przez użytkownika pozostają osobno w `%LOCALAPPDATA%\VisualSubSync-RS\profiles.json`. To lokalne dane wrażliwe, przechowywane bez szyfrowania. Nie publikuj ich razem z filmem ani w repozytorium.

Ikona Windows pochodzi z [VisualSubSync Enhanced, Resources/VSS.ico](https://github.com/Red5goahead/VisualSubSync-Enhanced/blob/HEAD/Resources/VSS.ico).

### Czcionki i sprawdzanie pisowni

W **Ustawieniach** można osobno wybrać krój i rozmiar czcionki edytora (domyślnie 18 px) i listy napisów (14 px). Kliknij nazwę bieżącej czcionki, aby zobaczyć zainstalowane kroje.

[Hunspell 1.7.6](https://github.com/hunspell/hunspell/tree/v1.7.6) jest wbudowany w EXE. Cargo kompiluje źródła z `vendor/hunspell` przy użyciu kompilatora C++17 (na Windows MSVC z Visual Studio Build Tools). Użytkownik nie potrzebuje osobnej biblioteki Hunspell DLL. Wybierz **Ustawienia → Sprawdzanie pisowni → Język słownika**. Wybór włącza Hunspell i trafia do pola `Dictionary` przy zapisie projektu. Słowa dodane przez użytkownika są przechowywane osobno dla każdego słownika. Domyślnie program pomija wymowę w `[…]`. Dla napisów SDH włącz **Sprawdzaj tekst w [ ]** w ustawieniach pisowni. Opcja działa niezależnie od statystyk. Kliknij podkreślony wyraz prawym przyciskiem, aby wybrać poprawkę lub dodać go do własnego słownika. Opcja **Dodatkowe sugestie SymSpell** podpowiada częste słowa różniące się jedną literą lub zamianą sąsiednich liter. Program nie poprawia tekstu automatycznie.

Przy pierwszym użyciu program pobiera przez systemowy `curl.exe` [wybrany słownik Hunspell](https://github.com/LibreOffice/dictionaries/tree/79195b017e6d70151337856c59e7d13d311d6630) oraz przy włączonym SymSpell i dostępnej liście dla języka [listę częstotliwości FrequencyWords](https://github.com/hermitdave/FrequencyWords/tree/525f9b560de45753a5ea01069454e72e9aa541c6/content/2018). Po sprawdzeniu SHA-256 zapisuje je w `%LOCALAPPDATA%\VisualSubSync-RS\Dictionaries`. Kolejne sprawdzenia działają offline. Tekst napisów pozostaje na komputerze.

**Ustawienia → Pomijaj w statystykach** pozwala osobno wyłączyć z obliczeń tekst w `[]`, `()` i `{}`. Domyślnie wszystkie trzy są pomijane. Tagi ASS i HTML zawsze są pomijane.

**Ustawienia → Czyszczenie plików** usuwa po potwierdzeniu wybraną kategorię. Kopie odzyskiwania są w folderze `Recovery`, kopie .bak i autozapisy dotyczą całego folderu napisów, a pamięć fali dotyczy bieżącego pliku multimedialnego. Program pomija otwarte napisy, pliki VO i ostatni aktywny autozapis.

### Szerokość edytora i pól VO

Przeciągnij separator między polami Edit, VO i VO#2. Dwuklik w separator przywraca równe szerokości. Program zapamiętuje proporcje osobno dla dwóch i trzech widocznych pól. W **Preferences → Fonts** można wyłączyć licznik znaków przy liniach edytora.


Kolory ramek napisów na fali są wspólne dla wszystkich projektów. Ustawienie z **Ustawienia → Ramki napisów** ma pierwszeństwo przed polem `SubtitleBorder` w pliku projektu.

### Test głosu bez diaryzacji (eksperymentalny, Windows x64)

Wczytaj nagranie i napisy z czasami. Wybierz ścieżkę nad falą, zaznacz kilkanaście
kwestii i otwórz **Tools → Voice test**. Możesz też wybrać napisy mieszczące się
w pierwszych pięciu minutach lub cały zestaw. Test korzysta z bieżącego źródła
audio (także gotowego RoFormera) i ustawienia kanału centralnego.
Nie wymaga instalacji pyannote ani tokenu HF.

**Run test** przygotowuje oddzielne środowisko Pythona i pobiera model
[audEERING Wav2Vec2](https://huggingface.co/audeering/wav2vec2-large-robust-24-ft-age-gender)
na licencji [CC BY-NC-SA 4.0](https://creativecommons.org/licenses/by-nc-sa/4.0/).
Tylko zastosowania niekomercyjne na warunkach tej licencji. Zarezerwuj kilka GB.
Przetwarzanie odbywa się lokalnie na CPU. Plik tymczasowy zajmuje około 115 MB
na godzinę od pierwszego do ostatniego wybranego napisu.

Wyniki female, male i child są ocenami modelu akustycznego. Nie ustalają płci,
wieku ani rodzaju gramatycznego. Wynik poniżej 80% oznacza „Do odsłuchu”.
Próg jest eksperymentalny. Program pomija fragmenty krótsze niż 0,8 s,
dłuższe niż 12 s, bardzo ciche i poza nagraniem. Nie wykrywa nakładających się
głosów, muzyki ani zmian rozmówcy. ▶ odtwarza kwestię, a „Kopiuj wyniki”
kopiuje tabelę TSV. Test nie zmienia napisów, pól Actor ani danych projektu.

Aby ocenić przydatność dla tłumaczenia, najpierw ręcznie opisz próbkę kwestii
wymagających odmiany. Uwzględnij różne osoby, hałas i dialogi. Po teście
policz oddzielnie błędne wskazania oraz odsetek kwestii bez rozstrzygnięcia.
Porównaj tę samą próbkę przed separacją RoFormer i po niej.

W kolumnie **Forma** przyciski **Ż / M** (ang. **F / M**) zapisują oczekiwany
rodzaj gramatyczny tylko na czas otwarcia okna. Kliknij ponownie, żeby usunąć
oznaczenie. Pomijaj kwestie bez jednoznacznego wzorca. Zgodność to liczba
trafień podzielona przez liczbę rozstrzygniętych, ręcznie opisanych kwestii.
Klasa child, słabe wskazania oraz pominięte próbki trafiają do „Bez decyzji”.
Kopia TSV zawiera także oznaczenia ręczne w kolumnie expected.
