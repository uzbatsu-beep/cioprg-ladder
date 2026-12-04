# HELP.01 — Engineering Help Center

Approved scope: offline help, instruction reference, context F1, guides, addresses/files, diagnostics, Ladder and timing examples, interactive Boolean examples, RU/EN, CLI/keys. Single PR, no new dependencies.

## Sources and evidence (2026-12-04)

- [YRC1000 Concurrent I/O R12 official contents](https://knowledge.motoman.com/hc/en-us/articles/40670912825362-YRC1000-OPTIONS-INSTRUCTIONS-FOR-CONCURRENT-I-O-R12), manual 178648-1CD: section headings 12.2.1–34 verified. Full PDF was inaccessible in this research session. Existing instr.rs is the source of detailed parameters; not independently re-certified.
- [Concurrent I/O Overview](https://knowledge.motoman.com/hc/en-us/articles/1500012236161-Concurrent-I-O-Overview): official overview, separate system/user ladders, controller-specific I/O maps, source-file and group/block-transfer context, links to DX100 (155491-1CD), DX200 (165294-1CD).
- DX100 and DX200 manuals linked but PDF access failed. No blanket compatibility assertion. SET/RST absent from verified contents; OUT-NOT present in app but not separately listed in index. GRP is display alias, PART/END markers. No invented instruction entries. Existing catalog retains its source labels; Help adds evidence status.
- Illustrations are original, generated from synthetic LST via existing parser/layout/renderer, not reproduced manual pages. Timing diagrams conceptual; not scan simulator. CNT drawing reflects current parser, not a guarantee of exact controller symbol; verify against manual.
- No remote fetching at runtime. External links only on explicit click. RU/EN article text and existing descriptions; parameter types and detailed notes retain original wording where translation unavailable.

## QA
H-01 navigation, resize, themes, language, history, standalone --library.
H-02 37 catalog records, source references, exact lookup, bilingual full-text query.
H-03 context F1 (selected source, block parameter, contact, signal, focused search, no selection); diagnostic and right-click links.
H-04 synthetic examples, graphics, timing TMR/CNT/PLS/PLF, interactive AND/OR/AND-NOT; source copy.
H-05 user guide, formats, export, CLI, keys, diagnostics, offline startup.
H-06 regression of Ladder and source synchronization, comments, workspace settings, search, legacy CLI.
Manual QA pending. GUI-NEXT D-04/06/08 remain open.
