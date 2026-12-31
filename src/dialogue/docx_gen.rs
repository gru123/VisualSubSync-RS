use super::ass::{
    Tryb, Zdarzenie, czy_czerwony_napis, formatuj_kod_czasowy, rozbij_na_runy, separator_i_tryb,
    tylko_w_nawiasach,
};
use super::config::Config;
use docx_rs::*;
use std::fs;
use std::path::Path;

fn cm_to_twips(cm: f64) -> i32 {
    (cm * 566.929) as i32
}

fn pt_to_twips(pt: f64) -> u32 {
    (pt.max(0.0) * 20.0) as u32
}

fn pt_to_halfpoints(pt: f64) -> usize {
    (pt.max(1.0) * 2.0) as usize
}

/// Akapit z pojedynczą krawędzią dolną - linia oddzielająca sceny/pauzy.
///
/// UWAGA: `ParagraphProperty::set_border()` z docx-rs, gdy `borders` jest jeszcze
/// puste, wewnętrznie woła `ParagraphBorders::default()`, która ustawia
/// obramowanie na WSZYSTKICH czterech krawędziach (nie tylko tej jednej, którą
/// się poda) - w efekcie zamiast linii wychodzi prostokąt. Dlatego budujemy
/// `ParagraphBorders` ręcznie, zaczynając od `with_empty()`, i ustawiamy tylko
/// dolną krawędź.
fn akapit_z_linia(cfg: &Config, odstep: bool) -> Paragraph {
    let after = if odstep {
        pt_to_twips(cfg.paragraph_spacing_pt)
    } else {
        0
    };
    let mut p = Paragraph::new().line_spacing(
        LineSpacing::new()
            .line_rule(LineSpacingType::Auto)
            .line(360)
            .before(0)
            .after(after),
    );
    let borders = ParagraphBorders::with_empty().set(
        ParagraphBorder::new(ParagraphBorderPosition::Bottom)
            .val(BorderType::Single)
            .size(10)
            .space(1)
            .color("auto"),
    );
    p.property = p.property.set_borders(borders);
    p
}

fn pusty_akapit(cfg: &Config, odstep: bool) -> Paragraph {
    let after = if odstep {
        pt_to_twips(cfg.paragraph_spacing_pt)
    } else {
        0
    };
    Paragraph::new().line_spacing(
        LineSpacing::new()
            .line_rule(LineSpacingType::Auto)
            .line(360)
            .before(0)
            .after(after),
    )
}

/// Akapit kwestii dialogowej: wysunięcie (ujemne wcięcie pierwszej linii) + tabulator.
fn akapit_kwestii(cfg: &Config, odstep: bool) -> Paragraph {
    let wciecie = cm_to_twips(cfg.indent_cm);
    let after = if odstep {
        pt_to_twips(cfg.paragraph_spacing_pt)
    } else {
        0
    };
    Paragraph::new()
        .indent(
            Some(wciecie),
            Some(SpecialIndentType::Hanging(wciecie)),
            None,
            None,
        )
        .add_tab(Tab::new().pos(wciecie as usize))
        .line_spacing(
            LineSpacing::new()
                .line_rule(LineSpacingType::Auto)
                .line(360)
                .before(0)
                .after(after),
        )
}

fn run_tekst(
    text: &str,
    bold: bool,
    italic: bool,
    kolor_tla_hex: Option<&str>,
    cfg: &Config,
) -> Run {
    let mut r = Run::new()
        .add_text(text.strip_suffix('\t').unwrap_or(text))
        .fonts(
            RunFonts::new()
                .ascii(&cfg.font)
                .hi_ansi(&cfg.font)
                .cs(&cfg.font),
        )
        .size(pt_to_halfpoints(cfg.font_size_pt));
    if text.ends_with('\t') {
        r = r.add_tab();
    }
    if bold {
        r = r.bold();
    }
    if italic {
        r = r.italic();
    }
    if let Some(hex) = kolor_tla_hex {
        r = r.shading(
            Shading::new()
                .shd_type(ShdType::Clear)
                .color("auto")
                .fill(hex),
        );
    }
    r
}

fn naglowek_z_numeracja(cfg: &Config) -> Header {
    let run_prefix = run_tekst("Page | ", true, false, None, cfg);
    let run_page = Run::new()
        .add_field_char(FieldCharType::Begin, false)
        .add_instr_text(InstrText::PAGE(InstrPAGE::new()))
        .add_field_char(FieldCharType::Separate, false)
        .add_text("1")
        .add_field_char(FieldCharType::End, false)
        .bold()
        .fonts(RunFonts::new().ascii(&cfg.font).hi_ansi(&cfg.font))
        .size(pt_to_halfpoints(cfg.font_size_pt - 2.0));
    let p = Paragraph::new()
        .align(AlignmentType::Right)
        .add_run(run_prefix)
        .add_run(run_page);
    Header::new().add_paragraph(p)
}

/// Zapisuje dokument jako DOCX z kompresją Deflate.
///
/// `docx-rs` zapisuje wszystkie pliki w archiwum bez kompresji (na sztywno
/// `CompressionMethod::Stored`), przez co plik jest kilka-kilkanaście razy większy
/// niż z Worda. Dlatego najpierw pakujemy dokument do bufora w pamięci, a potem
/// przepisujemy zawartość do właściwego pliku, tym razem skompresowaną.
fn zapisz_skompresowany(docx: Docx, sciezka: &Path) -> Result<(), Box<dyn std::error::Error>> {
    use std::io::Cursor;

    let mut bufor = Cursor::new(Vec::new());
    docx.build().pack(&mut bufor)?;
    bufor.set_position(0);

    let mut wejscie = zip::ZipArchive::new(bufor)?;
    let mut wyjscie = zip::ZipWriter::new(fs::File::create(sciezka)?);
    let opcje = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);

    for i in 0..wejscie.len() {
        let mut plik = wejscie.by_index(i)?;
        // name_raw() zamiast name(): od zip 9 name() zwraca Result, a name_raw() działa tak samo
        // we wszystkich wersjach (nazwy w DOCX są czystym ASCII).
        let nazwa = String::from_utf8_lossy(plik.name_raw()).into_owned();
        if plik.is_dir() {
            wyjscie.add_directory(nazwa, opcje)?;
        } else {
            wyjscie.start_file(nazwa, opcje)?;
            std::io::copy(&mut plik, &mut wyjscie)?;
        }
    }
    wyjscie.finish()?;
    Ok(())
}

/// Generuje dokument DOCX z listy zdarzeń, zgodnie z konfiguracją `cfg`.
pub fn generuj_docx(
    zdarzenia: &[Zdarzenie],
    cfg: &Config,
    sciezka_docx: &Path,
    stopka_cs: Option<i64>,
) -> Result<(), Box<dyn std::error::Error>> {
    let interval_cs: Option<i64> = if cfg.interval_s > 0.0 {
        Some((cfg.interval_s * 100.0).round() as i64)
    } else {
        None
    };

    let mut docx = Docx::new()
        .default_fonts(
            RunFonts::new()
                .ascii(&cfg.font)
                .hi_ansi(&cfg.font)
                .cs(&cfg.font),
        )
        .default_size(pt_to_halfpoints(cfg.font_size_pt))
        .page_margin(
            PageMargin::new()
                .top(cm_to_twips(2.25))
                .left(cm_to_twips(1.0))
                .right(cm_to_twips(1.0))
                .bottom(cm_to_twips(1.0)),
        );

    if cfg.page_numbers {
        docx = docx.header(naglowek_z_numeracja(cfg));
    }

    // --- nagłówek listy ---
    docx = docx.add_paragraph(
        Paragraph::new()
            .align(AlignmentType::Center)
            .line_spacing(
                LineSpacing::new()
                    .line_rule(LineSpacingType::Auto)
                    .line(360),
            )
            .add_run(
                run_tekst(&cfg.title, true, false, None, cfg)
                    .size(pt_to_halfpoints(cfg.font_size_pt + 2.0)),
            ),
    );
    docx = docx.add_paragraph(
        Paragraph::new()
            .align(AlignmentType::Center)
            .add_run(run_tekst(&cfg.translator, true, false, None, cfg)),
    );
    docx = docx.add_paragraph(akapit_z_linia(cfg, false));
    docx = docx.add_paragraph(pusty_akapit(cfg, false));

    // --- stan akumulacji kwestii ---
    let mut biezacy_akapit: Option<Paragraph> = None;
    let mut biezaca_osoba: Option<String> = None;
    let mut ostatni_koniec: Option<i64> = None;
    let mut ostatni_znacznik_czas: Option<i64> = None;
    // true, gdy bieżąca wypowiedź zaczęła się od linii w samych nawiasach (bez TC) i czeka
    // na pierwszą linię z tekstem poza nawiasem, która dostanie kod czasowy
    let mut tc_oczekuje = false;

    for ev in zdarzenia {
        if ev.scene {
            if let Some(p) = biezacy_akapit.take() {
                docx = docx.add_paragraph(p);
            }
            docx = docx.add_paragraph(akapit_z_linia(cfg, false));
            docx = docx.add_paragraph(pusty_akapit(cfg, false));
            docx = docx.add_paragraph(akapit_kwestii(cfg, true).add_run(run_tekst(
                &formatuj_kod_czasowy(ev.start),
                true,
                false,
                None,
                cfg,
            )));
            biezaca_osoba = None;
            ostatni_koniec = None;
            ostatni_znacznik_czas = None;
            tc_oczekuje = false;
            if ev.text.trim().is_empty() {
                ostatni_koniec = Some(ev.end);
                continue;
            }
        }

        let is_napis = cfg.card_actors.iter().any(|n| n == &ev.name);
        let kod_czasowy = formatuj_kod_czasowy(ev.start);
        // CARD (plansze) zawsze dostaje TC, więc reguły nawiasów go nie dotyczą
        let tylko_nawias = !is_napis && tylko_w_nawiasach(&ev.text);
        let kolor: Option<&str> = if is_napis {
            if czy_czerwony_napis(&ev.text, cfg) {
                Some(cfg.highlight_color.as_str())
            } else {
                Some(cfg.card_color.as_str())
            }
        } else {
            None
        };

        let kontynuacja = biezacy_akapit.is_some()
            && biezaca_osoba.as_deref() == Some(ev.name.as_str())
            && !is_napis;

        if !kontynuacja {
            if let Some(mut p) = biezacy_akapit.take() {
                // Zmiana osoby (albo kwestia po CARD-ie): jeśli między kwestiami jest
                // pauza, zaznaczamy ją na końcu poprzedniej linii (tak jak w oryginalnym
                // skrypcie RTF). Kod czasowy następnej kwestii jest drukowany niżej.
                if let Some(koniec) = ostatni_koniec {
                    let (sep, _) = separator_i_tryb(ev.start - koniec, cfg);
                    let sep = sep.trim();
                    if !sep.is_empty() {
                        p = p.add_run(run_tekst(&format!(" {}", sep), false, false, None, cfg));
                    }
                }
                docx = docx.add_paragraph(p);
            }
            let mut p = akapit_kwestii(cfg, true);
            p = p.add_run(run_tekst(
                &format!("{}\t", ev.name),
                true,
                false,
                kolor,
                cfg,
            ));
            if !tylko_nawias {
                p = p.add_run(run_tekst(
                    &format!("{} ", kod_czasowy),
                    true,
                    false,
                    kolor,
                    cfg,
                ));
            }
            biezacy_akapit = Some(p);
            biezaca_osoba = Some(ev.name.clone());
            tc_oczekuje = tylko_nawias;
            ostatni_znacznik_czas = if tylko_nawias { None } else { Some(ev.start) };
        } else {
            let pauza = ev.start - ostatni_koniec.unwrap_or(ev.start);
            let (sep, tryb) = separator_i_tryb(pauza, cfg);
            let mut p = biezacy_akapit.take().unwrap();

            if !sep.is_empty() {
                p = p.add_run(run_tekst(&sep, false, false, None, cfg));
            }

            match tryb {
                Tryb::NowaLinia => {
                    docx = docx.add_paragraph(p);
                    p = akapit_kwestii(cfg, true).add_run(run_tekst("\t", false, false, None, cfg));
                    // UWAGA: tu NIE resetujemy ostatni_znacznik_czas - w tej gałęzi
                    // nie drukujemy kodu czasowego, więc odliczanie interwału musi trwać dalej.
                }
                Tryb::NowaLiniaZTc => {
                    docx = docx.add_paragraph(p);
                    p = akapit_kwestii(cfg, true).add_run(run_tekst("\t", false, false, None, cfg));
                    if tylko_nawias {
                        // linia w samych nawiasach: bez TC, dostanie go następna z tekstem
                        tc_oczekuje = true;
                    } else {
                        p = p.add_run(run_tekst(
                            &format!("{} ", kod_czasowy),
                            true,
                            false,
                            None,
                            cfg,
                        ));
                        tc_oczekuje = false;
                        ostatni_znacznik_czas = Some(ev.start);
                    }
                }
                Tryb::Kontynuacja => {
                    if sep.is_empty() {
                        p = p.add_run(run_tekst(" ", false, false, None, cfg));
                    }
                }
            }

            if !tylko_nawias {
                if tc_oczekuje {
                    // pierwsza linia z tekstem po linii(ach) w samych nawiasach - tu stawiamy TC
                    p = p.add_run(run_tekst(
                        &format!("{} ", kod_czasowy),
                        true,
                        false,
                        None,
                        cfg,
                    ));
                    tc_oczekuje = false;
                    ostatni_znacznik_czas = Some(ev.start);
                } else if let (Some(interval), Some(ostatni)) = (interval_cs, ostatni_znacznik_czas)
                {
                    // dodatkowy znacznik czasowy w długiej, nieprzerwanej wypowiedzi
                    if ev.start - ostatni >= interval {
                        p = p.add_run(run_tekst(
                            &format!("{} ", formatuj_kod_czasowy(ev.start)),
                            true,
                            false,
                            None,
                            cfg,
                        ));
                        ostatni_znacznik_czas = Some(ev.start);
                    }
                }
            }

            biezacy_akapit = Some(p);
        }

        let mut p = biezacy_akapit.take().unwrap();
        for (text, bold, italic) in rozbij_na_runy(&ev.text) {
            p = p.add_run(run_tekst(&text, bold, italic, kolor, cfg));
        }
        biezacy_akapit = Some(p);

        if is_napis {
            // CARD zawsze stoi osobno: nie łączymy z nim kolejnych kwestii. Akapit
            // zamknie się przy następnej kwestii (żeby mógł dostać znacznik pauzy).
            biezaca_osoba = None;
        }

        ostatni_koniec = Some(ev.end);
    }

    if let Some(p) = biezacy_akapit.take() {
        docx = docx.add_paragraph(p);
    }

    // --- stopka listy ---
    let ostatni_kod = formatuj_kod_czasowy(stopka_cs.or(ostatni_koniec).unwrap_or(0));
    docx = docx.add_paragraph(akapit_z_linia(cfg, false));
    docx = docx.add_paragraph(pusty_akapit(cfg, false));
    docx = docx.add_paragraph(akapit_kwestii(cfg, true).add_run(run_tekst(
        &ostatni_kod,
        true,
        false,
        None,
        cfg,
    )));

    docx = docx.add_paragraph(
        Paragraph::new()
            .line_spacing(
                LineSpacing::new()
                    .line_rule(LineSpacingType::Auto)
                    .line(360) // 360 = odstęp 1.5 wiersza (240 = pojedynczy)
                    .before(0)
                    .after(pt_to_twips(cfg.paragraph_spacing_pt)), // odstęp PO akapicie
            )
            .add_run(run_tekst(&cfg.footer_version, true, false, None, cfg)),
    );
    docx = docx.add_paragraph(
        Paragraph::new()
            .line_spacing(
                LineSpacing::new()
                    .line_rule(LineSpacingType::Auto)
                    .line(360)
                    .before(0)
                    .after(pt_to_twips(cfg.paragraph_spacing_pt)),
            )
            .add_run(run_tekst(&cfg.footer_text, true, false, None, cfg)),
    );
    docx = docx.add_paragraph(
        Paragraph::new()
            .line_spacing(
                LineSpacing::new()
                    .line_rule(LineSpacingType::Auto)
                    .line(360),
            )
            .add_run(run_tekst(&cfg.footer_narrator, true, false, None, cfg)),
    );

    zapisz_skompresowany(docx, sciezka_docx)
}
