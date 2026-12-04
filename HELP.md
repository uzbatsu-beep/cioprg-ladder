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
HELP.01 manual QA accepted after PR #20 (see final acceptance below). D-04 accepted; D-06 and D-08 remain open.

## Additional source checks and parser correction

Consulted HTML mirrors of [YRC1000](https://www.manualzz.com/doc/84663174/yaskawa-motoman-yrc1000-owner-s-manual), [DX200](https://manualzz.com/doc/84662547/yaskawa-motoman-dx200-concurrent-i-o-owner-s-manual), [DX100 Rev2](https://studylib.net/doc/27476996/dx100---concurrent-io-rev2). §§12.2.10–11 show direct PART 1 → PART 2 and one final END; §§12.2.12 agree on TMR time base and register format in the consulted editions. These are third-party text copies, not authenticated official PDFs. DX100 Rev2 contents stop at ROR before arithmetic flags; BMOV/CMP not listed in that edition, not proof of absence in every DX100 version. PAR-END correction allows the documented boundary only, still checks final END and unexpected boundaries, with three regressions; the historical 324-network file was audited on Build 47305286136 with zero warnings; PAR-END not reproduced, and a distinct CNT boundary defect was found by independent source audit. No actual controller test or blanket compatibility claim. Existing source labels for other parameters remain unverified in full.

Review: original examples use auxiliary relay addresses, AND-STR/OR-STR demonstrate composite conditions. Before PR #21 CNT used a dedicated illustrative C/R/Q sketch; PR #21 replaces it with the shared renderer for distinct Count/Reset and completion Q. It is not an exact pendant symbol. Links to source copies appear in Help. Timing diagrams are discrete teaching sketches, not controller scan models.

## HELP.01.FIX — repeat acceptance

Baseline: Windows build 47274706696, H-01 PASS, H-02 FAIL, H-03 PASS, H-04 FAIL, H-05 FAIL, H-06 PASS, H-07 PASS. Five screenshots show horizontal article layout, hidden content, and a mismatch between highlighted navigation and the rendered SIG-BMOV article. Root cause found in the source: article ScrollArea inherited horizontal layout and was given a minimum rather than a bounded width. The fix introduces a separate vertical article UI, text wrapping, vertical scrolling, same-frame tree navigation, structured article sections, code blocks, and discrete teaching models. No new dependencies, controller access or change to the core parser.

Repeat on Windows NEXT artifact built from the fix head. Do not infer visual acceptance from green CI.

| Check | Acceptance |
| --- | --- |
| HF-01 | Quick start, STR, BMOV, SIG-BMOV show separate titles, paragraphs, syntax, parameters and sources; no single-line article. |
| HF-02 | Resize to 800×600 and larger; drag splitter; scroll to final article section; no article-wide horizontal scroll or clipped prose. |
| HF-03 | Quick start, Contacts, STR, AND-STR, CNT render original Ladder or explicitly labeled functional sketch; compare source. |
| HF-04 | Learning examples AND/OR/AND-NOT all input combinations; TMR three steps, CNT three rising edges plus reset priority, PLS rising and PLF falling edges; all offline teaching only. |
| HF-05 | Internal links change article; external source links visible and open only when clicked. |
| HF-06 | Select SIG-BMOV → AND-STR → Workspace; article follows, Back/Forward/Home and search remain consistent; old scroll resets. |
| HF-07 | No repeated opcode prefix in navigation; guide categories and article headings readable. |
| HF-08 | Repeat in RU and EN, including long articles and code. Original detailed catalog notes/parameter types may remain Russian as explicitly disclosed. |
| HF-09 | Disconnect network; open --library and view guide, instruction diagrams, timing and interactive examples. |
| HF-10 | Existing H-01–H-07 plus all automated regression suites; original real-file PAR-END audit remains separate. |

Status: manual QA pending. No public release or merge before review. The source evidence limitations above remain unchanged.

### HF-05 follow-up — external URLs

Manual acceptance of initial PR #19: HF-01–04 and HF-06–10 PASS; HF-05 FAIL. HF-10.01–10.10 PASS. Build 47285287541 CI completed successfully. Screenshots show internal links working and all external documentation links failing to open. eframe defaults are disabled and its links feature is not enabled. Windows NEXT now dispatches built-in HTTPS documentation URLs via ShellExecuteW (windows-sys 0.61.2 already present in Cargo.lock, now direct Windows-only dependency); no shell command interpolation, no runtime automatic fetching. Copy URL is available beside every external link; status reports OS dispatch, not remote site availability. Non-Windows launch is explicitly unsupported; copying remains available.

Additional source: [DX100 Concurrent I/O, 155491-1CD Rev. 0, PDF](https://gab.wallawalla.edu/~ralph.stirling/classes/engr480/docs/Motoman/dx100_concurrent_io_155491-1CD.0.pdf), university-hosted copy, 388 pages indexed; no blanket semantics recertification. PDF not bundled. WTECH directory access remains unconfirmed.

Targeted repeat acceptance on the updated build:
- HF-05.01 internal article navigation (including Back/Forward).
- HF-05.02 YRC1000 R12 and Concurrent I/O Overview open in default browser on Windows.
- HF-05.03 DX100 Rev. 0 PDF and third-party links dispatch to default browser; distinguish browser launch from remote HTTP errors.
- HF-05.04 Copy URL produces the exact HTTPS address; hover shows URL; dispatch error offers manual fallback.
- HF-05.05 Offline Help and existing project remain usable; no automatic network access.

HF-05.01–05.05 PASS reported by owner, no remarks; PR #20 merged, CI 47303300236 and 47303237897 SUCCESS. HF-01–10 and HF-10.01–10.10 accepted. See [acceptance comment](https://github.com/uzbatsu-beep/cioprg-ladder/pull/20#issuecomment-7408355067). Exact manual retest artifact ID not supplied.
