# VisualSubSync RS interface translations

English (`en.json`) is the default and fallback. Polish, French, Italian, Spanish (`es-ES`, `es-419`), German, Greek, Japanese, Korean, Ukrainian, Simplified Chinese (`zh-Hans`) and Traditional Chinese (`zh-Hant`) share the English base keys. Edit the values only. Keep keys stable when correcting the wording. These UTF-8 files are embedded at build time.

For new strings, use a short key such as `drive.retry` and call `tr("drive.retry")` from the UI. Use English identifiers in Rust, including label tables and worker messages. Add the English text to `en.json` and translations to the other catalogs. Keep project fields and internal identifiers independent of the UI language.

Use **dialogue** for spoken exchanges, **dialog** for a window, **Retry** for failed operations and **Redo** for editing history. Keep `{n}` and `{total}` in counter labels. For `counted`, use the base key for the general plural, `.one` for singular and `.few` for Polish and Ukrainian paucal forms. The subtitle list menu supplies configured shortcuts at runtime. Preserve other keyboard combinations, punctuation that indicates a pending operation, and units.

Run `cargo test --bin vss-dark i18n::` after edits. Adding another language also requires registering it in the language selector, lookup code and `js_syntax::api_manual`. JavaScript API manuals and plugin metadata currently have separate sources.
