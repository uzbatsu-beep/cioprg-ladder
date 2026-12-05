# TRACE — Logical Dependency Tracing

## Approved product scope

TS-01–10 approved by owner, no additions. TR-01–20 is the roadmap: quickly understand signal context for troubleshooting interlocks, robot–PLC interface and impact analysis. Offline, read-only, no scan simulation. TRACE.01 core; TRACE.02 interactive workspace; TRACE.03 semantic expansion/engineering acceptance. Windows-first, no new dependencies, one focused PR per stage.

| Decision | Implementation |
|---|---|
| TS-01/02/03 | Typed Rust graph, structural + semantic potential influence, not runtime truth |
| TS-04 | Backward, Forward, Both, directed Path |
| TS-05/06 | Independent CNT C/R, Q, TMR, data flow, YRC1000 implicit effects, all write occurrences and source order |
| TS-07 | Default depth 2 signal hops, 250 returned nodes, adjustable |
| TS-08 | Interactive Boolean investigation deferred to TRACE.02 |
| TS-09/10 | Standard library, locked Windows CI, TE-A01–12 |

## API and invariants

- `trace::Graph::build(&Program, Profile::Yrc1000)` is read-only. Choose the controller profile explicitly; `Unspecified` does not invent arithmetic flag effects. The current instruction catalogue is YRC1000-oriented, not independently certified for other models.
- `Graph::trace(address, Direction, Limits)`, `Graph::path(from, to, Limits)`, `Graph::writers(address)`. Nodes/edges/diagnostics accessible by ID. IDs valid only for one document revision. Build/cache per document will be integrated in TRACE.02; no GUI/CLI changes in TRACE.01.
- Signal nodes, expression nodes (AND/OR/contact/NOT/true), instruction occurrences, state nodes, constants and unresolved operands. `Source`: zero-based section, one-based network within section, one-based LST line, optional zero-based operand/lane. A composite expression is anchored to its condition span, not a fabricated exact AND/OR instruction. Contact leaves and output/operand occurrences have exact source lines.
- The graph preserves control, data, writes, inverted writes, latch set/reset, count/reset/preset/current value/Q, previous state, and implicit flag writes. State nodes represent dependencies on history, not a controller state value. Conditional data writes may retain old values. Structural feedback is not a fault.
- Both = union of independent directed searches, never undirected connected component. Depth counts signal hops; intermediate expression/operation/state nodes consume node budget but not signal hops. At depth frontier traversal stops. Both uses a shared node budget, backward first; explicit truncation if forward cannot fit. Path minimizes signal hops within bounds; a found path is potential influence, not proof of Boolean sensitization. NotFound only within a complete model and untruncated search; otherwise Indeterminate. A path from a signal to itself may have length zero.
- Cycle detection uses iterative SCC on returned edges only; truncation can hide cycles. No claim of absence outside the returned graph.
- Canonical bit and register identity; W# query resolves to constituent bit roots, not bidirectional alias edges. Missing lanes explicit. Byte operands are expanded by instruction semantics; a bit query #...0 is still a bit, not a group query.
- GSTR/GOUT and aligned same-kind MOV/BMOV pair corresponding lanes separately; source GSTR and destination GOUT lines retained. Same-kind register BMOV works at whole-register granularity; odd/mixed/overlap cases potential, with diagnostics. Mixed width MOV and bitwise/shift/conversion data are conservative potential influences, not exact bit formulas. The current explicit XREF index is unchanged; TRACE can expand a byte even where XREF only exposes its base. Partial coverage must remain visible.
- MUL covers D and D+1, register namespace/operand type limits conservative. TMR/CNT distinct completion state Q and current register; non-M current register references potential. SET/RST accepted by parser but not verified YRC1000 catalogue, therefore potential. PLS/PLF history represented, not simulated.
- Implicit YRC1000 flags separate from explicit writes; calculated effects use data and guard, documented clear has no false data dependency. No reaching-definitions, scan-order selection of effective write, or runtime value calculation. Multiple writes retained sorted by source order. Exact flag values not calculated.
- Parser/index warnings and unsupported cases mark IncompleteModel globally, even if a queried subgraph appears complete. NoLocalWriter/Reader only means absence in the listing, not confirmed physical I/O. Do not infer a PLC endpoint by address prefix. Unresolved operand nodes and Potential edges are visible. No production fixtures in Git.

## TE-A01–12

| ID | Automated regression |
|---|---|
| TE-A01 | Direction, multi-hop, path, Both excludes unrelated sibling |
| TE-A02 | AST AND/OR/NOT and inverted coil |
| TE-A03 | Control vs data, retention and SET/RST |
| TE-A04 | GRP, BMOV, MOV exact lanes; reject cross-lane paths |
| TE-A05 | Separate CNT C/R; Q drives OUT; TMR preset |
| TE-A06 | Arithmetic and MUL high word; calculated vs cleared flag; explicit profile |
| TE-A07 | All writers in source order |
| TE-A08 | SCC cycles and self-hold |
| TE-A09 | Exact provenance, repeated contact and deterministic graph |
| TE-A10 | Unsupported parser input, potential mixed range, absent root |
| TE-A11 | Depth/node limits, partial word and indeterminate path |
| TE-A12 | Read-only AST, explicit index and round-trip unchanged, demo |

Run `cargo test --locked --test trace` and full existing Debug/Release Windows CI, NEXT and strict QA-02. Test definitions are not PASS until executed. TRACE.02 will expose diagnostics/uncertainty and provenance through context menu, Tree/Graph/Ladder, Logic Inspector, Pin Root, history, focus, copy; TRACE.03 verifies practical tasks with real fixtures and extends exact coverage. No claim of online diagnosis or complete controller compatibility.

## TRACE.02 · GUI NEXT

В контекстном меню адреса в Ladder или в таблице сигналов выберите «Что влияет на сигнал?» либо «На что влияет сигнал?». Первая строка каждого вхождения содержит роль и номер строки LST. Кнопка «+» раскрывает связи. Щелчок по записи открывает Logic Inspector, по контакту — соответствующее вхождение в Ladder. Стрелка ↗ открывает источник любой строки. В режиме «Граф» стрелки направлены от причины к следствию, знак вопроса обозначает потенциальную связь. Граф строится по профилю YRC1000 при первом запросе к открытому документу.

### Ручная приёмка на Windows

Откройте `samples/demo.lst` в GUI NEXT и выполните три сценария. Результат ручной проверки фиксирует инженер.

| Сценарий | Действие | Ожидаемый результат |
|---|---|---|
| Блокировка | Из катушки #20020 открыть причины, выбрать OUT, раскрыть логику и перейти к инверсному контакту #10021 | Видны вложенные И/ИЛИ и НЕ. Ladder показывает AND-NOT в строке 21. «Назад» возвращает к месту записи |
| Обмен робот–ПЛК | Из таблицы сигналов открыть следствия #10010, закрепить корень, задать путь к #20010 | Путь проходит через контакт строки 10 и OUT строки 11. Дерево и граф дают один маршрут. Корень доступен при исследовании другого адреса |
| Модернизация | Из M010 открыть следствия и исследовать MOV и ADD | Видны места использования в строках 28 и 30, данные отделены от управляющего контакта. Копирование содержит адрес и строку. При лимите в один узел показана причина остановки |

Дополнительно проверить раздельные C/R для CNT M480, возврат из Ladder, отсутствие записи для #10010, неполный поиск пути и очистку истории при повторном открытии документа.


## TRACE.03.A — Semantic coverage and local engineering audit

- Same-width relay-byte WAND/WOR/WXOR/WNOT use separate dependency nodes per lane. The guard can influence every output lane; a data bit influences only the corresponding lane. This is a dependency model, not a Boolean value evaluator. Mixed-width operations and unsupported shift/conversion lane mappings retain conservative semantics.
- The local audit verifies parser/round-trip/stateful checks, signal coverage against the explicit index, and every graph edge's section/network/line provenance. It accepts an arbitrary local listing without embedding it in the repository. Word aliases are checked through constituent indexed bits. Zero diagnostics does not establish controller execution equivalence.
- Arithmetic flag consumers can see many writers across the listing. Keep source ordering and distinguish implicit writes; a structural path through a shared flag does not identify the instruction whose flag is effective at the read. TRACE.03.B should make this explicit in the interface, with source-relative navigation.
- TRACE.03.B: signal names and notes, occurrence navigation, diagnostic visibility and graph readability. TRACE.03.C: Windows engineering acceptance and performance with private fixtures; publish only after acceptance.

Run locally in PowerShell:

```powershell
$env:TRACE_CIO_FILE = "C:\local\CIOPRG.LST"
cargo test --locked --release --test trace trace_local_listing_coverage -- --ignored --nocapture
```

Keep production listings, name files and detailed engineering findings outside Git.


## TRACE.03.B — Engineering workspace

- The graph places causes left and effects right, keeps shared nodes unique, uses orthogonal links, adjustable zoom (50–150%), selection/path emphasis, and a distinct feedback marker. Feedback denotes structural cycles; potential relations remain marked.
- Signal names and notes are read from the current document, including contact captions, selected address details and graph tooltips. Ladder continues to use its configured annotations.
- For the selected address, the occurrence panel shows visible versus total graph read/write edges, with source-ordered lists independent of traversal limits. Each entry can jump to its LST source. For word queries the counts include constituent lane edges.
- Opening TRACE from a Ladder occurrence preserves its section/network/line context. When the address is an arithmetic flag and the selected occurrence is a read, the panel offers the nearest strictly preceding write in listing order. Full write history remains accessible with before/at/after markers. This is source ordering; runtime reaching definitions are still outside this static model.
- F1 while TRACE is active opens the bilingual engineering article. The article is also searchable from Engineering Help Center.

### TRACE.03.C — Windows acceptance

Use synthetic demo first, then the locally held engineering listing and private TA-01–10 report. Record PASS/FAIL for each case against the candidate build SHA. Additionally verify the following on Windows.

| Check | Expected |
|---|---|
| Named root, contact and graph node | Address remains visible; imported names and user notes available; selection details update after name import |
| Both, Path, Graph | Causes to the left, effects to the right; arrows follow dependency direction; path is highlighted, feedback marked; zoom and scrolling preserve selection |
| Multiple writers with a small node limit | Counts identify hidden edges; opening all writes permits jumping to a source beyond the traversal limit |
| Flag opened from an actual contact | Nearest strictly preceding writer shown with line; all writes before/after accessible; table-origin trace has no fabricated read context |
| History, pin, reload | Root context survives history and pin; reload clears document-specific trace IDs |
| F1 and Help search | TRACE help opens and includes scope, flag semantics, limits and occurrence navigation |

Local core TA-01–09 passed (9/9); TA-10 core timings were measured on Linux. Windows performance and manual TA-01–10 remain pending until performed on the candidate. Main CI 47493522257 passed both Windows jobs; this is not a manual acceptance result.
