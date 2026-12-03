//! Builds the self-contained HTML application: ladder diagrams plus search.

use std::fmt::Write;

use crate::model::{Out, Program};
use crate::svg::{esc, rung_svg};

const CSS: &str = r#"
:root{
  --bg:#eef1f5; --card:#fff; --ink:#111827; --mut:#64748b; --line:#cbd5e1;
  --acc:#005bac; --hl:#fde68a; --hl2:#f59e0b;
}
*{box-sizing:border-box}
html,body{margin:0}
body{background:var(--bg);color:var(--ink);font:14px/1.45 "Segoe UI",system-ui,Roboto,Arial,sans-serif}
header{position:sticky;top:0;z-index:20;display:flex;flex-wrap:wrap;gap:14px;align-items:center;
  justify-content:space-between;padding:9px 18px;background:#0b1220;color:#e5e7eb;
  box-shadow:0 2px 10px rgba(2,6,23,.35)}
.brand{display:flex;align-items:center;gap:11px;min-width:0}
.logo{width:34px;height:34px;border-radius:9px;background:linear-gradient(160deg,#0ea5e9,#005bac);
  display:grid;place-items:center;font:700 12px/1 ui-monospace,monospace;color:#fff;letter-spacing:.5px}
h1{margin:0;font-size:14.5px;font-weight:600;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.sub{font-size:11.5px;color:#94a3b8;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.find{display:flex;align-items:center;gap:6px;flex:1 1 420px;max-width:720px}
#q{flex:1;min-width:180px;padding:8px 11px;border-radius:8px;border:1px solid #334155;
  background:#111c2e;color:#e5e7eb;font:13px ui-monospace,Consolas,monospace}
#q::placeholder{color:#64748b}
#q:focus{outline:2px solid #3b82f6;outline-offset:0;border-color:transparent}
.cnt{font:12px ui-monospace,Consolas,monospace;color:#93c5fd;min-width:96px;text-align:right;white-space:nowrap}
button{background:#1e293b;color:#e5e7eb;border:1px solid #334155;border-radius:7px;
  padding:6px 9px;cursor:pointer;font-size:12px;line-height:1}
button:hover{background:#273449}
.shell{display:flex;align-items:flex-start}
aside{position:sticky;top:53px;flex:0 0 224px;width:224px;height:calc(100vh - 53px);overflow:auto;
  background:#fff;border-right:1px solid var(--line);padding:12px 0 24px}
aside h3{margin:12px 14px 6px;font-size:11px;letter-spacing:.08em;text-transform:uppercase;color:var(--mut)}
aside a{display:flex;justify-content:space-between;gap:8px;padding:5px 14px;color:#1f2937;
  text-decoration:none;font-size:12.5px}
aside a:hover{background:#eef4fb;color:var(--acc)}
aside a b{font-weight:600}
aside a span{color:var(--mut);font:11px ui-monospace,monospace}
.legend{padding:0 14px;font:11.5px ui-monospace,Consolas,monospace;color:#334155;line-height:1.9}
.legend i{display:inline-block;width:52px;color:var(--acc);font-style:normal}
main{flex:1;min-width:0;padding:14px 18px 90px}
.sec h2{display:flex;align-items:baseline;gap:10px;margin:16px 0 8px;font-size:13px;
  letter-spacing:.04em;text-transform:uppercase;color:#0f172a}
.sec h2 span{font:11.5px ui-monospace,monospace;color:var(--mut);text-transform:none;letter-spacing:0}
.rung{background:var(--card);border:1px solid var(--line);border-radius:10px;margin:0 0 9px;
  display:grid;grid-template-columns:66px minmax(0,1fr);box-shadow:0 1px 2px rgba(16,24,40,.05);
  scroll-margin-top:70px}
.rung.hit{border-color:var(--hl2);box-shadow:0 0 0 2px #fde68a inset}
.rung.cur{outline:2px solid var(--acc);outline-offset:1px}
.rung.hide{display:none}
.sec.hide{display:none}
.rn{display:flex;flex-direction:column;align-items:center;justify-content:center;gap:2px;
  border-right:1px dashed #e2e8f0;color:var(--mut);font:10.5px ui-monospace,monospace;padding:6px 0}
.rn .no{font-size:13px;font-weight:700;color:#334155}
.dia{overflow-x:auto;padding:3px 8px 3px 2px}
.dia svg{display:block}
.raw{grid-column:2;margin:0 8px 6px 2px}
.raw summary{cursor:pointer;color:var(--mut);font-size:11px;list-style:none;user-select:none}
.raw summary::-webkit-details-marker{display:none}
.raw summary:before{content:"▸ ";color:#94a3b8}
.raw[open] summary:before{content:"▾ "}
.raw pre{margin:5px 0 0;font:11.5px ui-monospace,Consolas,monospace;color:#334155;
  background:#f8fafc;border:1px solid #eef2f7;border-radius:6px;padding:6px 9px;overflow:auto}
mark{background:var(--hl);color:#111827;border-radius:2px;padding:0 1px}
.note{margin:0 0 4px 2px;font-size:11.5px;color:#7c2d12;background:#fff7ed;
  border:1px solid #fed7aa;border-radius:6px;padding:3px 8px}
.warn{margin:10px 0 4px;border:1px solid #fecaca;background:#fef2f2;border-radius:8px;
  padding:8px 12px;font-size:12px;color:#7f1d1d}
.warn b{display:block;margin-bottom:4px}
.warn ul{margin:0;padding-left:18px}
.empty{color:var(--mut);font-size:12px;margin:0 0 10px}
.ld{font-family:ui-monospace,Consolas,"Courier New",monospace}
.ld .wire{stroke:#1f2937;stroke-width:1.6}
.ld .rail{stroke:#0f172a;stroke-width:3}
.ld .bar{stroke:#1f2937;stroke-width:2.2}
.ld .nc{stroke:#b91c1c;stroke-width:2.2;fill:none}
.ld .paren{fill:none;stroke:#1d4ed8;stroke-width:2}
.ld .bx{fill:#f8fafc;stroke:#1d4ed8;stroke-width:1.4}
.ld text{fill:#111827;font-size:11px}
.ld text.lbl{fill:#0f172a;font-size:11px}
.ld text.neg{fill:#b91c1c}
.ld text.bt{font-weight:700;font-size:10.5px;fill:#1e3a8a}
.ld text.bd{font-size:10px;fill:#334155}
.ld text.mk{font-size:9px;fill:#1d4ed8;font-weight:700}
.ld text.hl{fill:#b45309;font-weight:700}
.ld .hit{fill:transparent;stroke:none}
.ld g[data-sig]{cursor:pointer}
.ld g[data-sig]:hover .hit{fill:rgba(0,91,172,.07)}
kbd{font:10.5px ui-monospace,monospace;background:#e2e8f0;border-radius:4px;padding:0 4px;color:#334155}
@media (max-width:900px){aside{display:none}main{padding:10px 10px 70px}.find{flex-basis:100%}}
"#;

const JS: &str = r#"
(function () {
  var q = document.getElementById('q');
  var cnt = document.getElementById('cnt');
  var cards = Array.prototype.slice.call(document.querySelectorAll('.rung'));
  var secs = Array.prototype.slice.call(document.querySelectorAll('.sec'));
  var hits = [], pos = -1;

  var meta = document.getElementById('search-index');
  var bitKeys = new Set(meta.getAttribute('data-bits').split(' '));
  var known = new Set(meta.getAttribute('data-known').split(' '));
  function key(q) {
    var u=q.toUpperCase(), m=u.match(/^(W#?|#|M)?([0-9]+)$/);
    if(m) {
      var n=m[2].replace(/^0+(?=\d)/,'');
      if(n.length>20 || (n.length===20 && n>'18446744073709551615')) return null;
      var pre=m[1]||'';
      if(pre==='M') return 'M'+n;
      if(pre[0]==='W') return 'W'+n.padStart(5,'0');
      if(!/[0-7]$/.test(n)) return null;
      return n.padStart(5,'0');
    }
    m=u.match(/^[TCDBI]([0-9]+)$/);
    if(m) {
      var v=m[1].replace(/^0+(?=\d)/,'');
      if(v.length<=19 || (v.length===20 && v<='18446744073709551615')) return u;
    }
    return null;
  }
  function query() {
    var raw=q.value.trim(), mode='auto', m=raw.match(/^(addr|read|write|op|text):/i);
    if(m){mode=m[1].toLowerCase();raw=raw.slice(m[0].length).trim();}
    var k=key(raw), u=raw.toUpperCase();
    if(mode==='auto'){
      if(/^#|^W#|^W\d+$/.test(u) || (k!==null && (/^[MTCDBI]/.test(u)||bitKeys.has(k)))) mode='addr';
      else if(known.has(u)) mode='op';
      else mode='text';
    }
    return {raw:raw,key:k,mode:mode,upper:u};
  }
  function matches(c,t) {
    if(!t.raw)return true;
    if(t.mode==='text')return (c.getAttribute('data-text')||'').indexOf(t.raw.toLowerCase())>=0;
    if(t.mode==='op')return (c.getAttribute('data-op')||'').split(' ').indexOf(t.upper)>=0;
    return t.key!==null && (c.getAttribute('data-'+t.mode)||'').split(' ').indexOf(t.key)>=0;
  }
  function paint(card,t) {
    var labels=card.querySelectorAll('svg text.lbl');
    for(var i=0;i<labels.length;i++){
      var v=labels[i].textContent.trim(), on=false;
      if(t.raw){
        if(t.mode==='op')on=v.toUpperCase()===t.upper;
        else if(t.mode==='text')on=v.toLowerCase().indexOf(t.raw.toLowerCase())>=0;
        else on=key(v)===t.key && t.key!==null;
      }
      labels[i].classList.toggle('hl',on);
    }
  }
  function apply() {
    var t=query(),found=0;
    cards.forEach(function(c){
      var ok=matches(c,t);
      c.classList.toggle('hide',!ok);
      c.classList.toggle('hit',ok&&!!t.raw);
      c.classList.remove('cur');
      if(ok)found++;
      paint(c,ok?t:{raw:''});
    });
    secs.forEach(function(s){s.classList.toggle('hide',!!t.raw&&!s.querySelector('.rung:not(.hide)'));});
    hits=t.raw?cards.filter(function(c){return !c.classList.contains('hide');}):[];
    pos=-1;
    cnt.textContent=t.raw?(found?found+' из '+cards.length:'нет совпадений'):cards.length+' цепей';
  }
  function go(step) {
    if (!hits.length) return;
    if (pos >= 0) hits[pos].classList.remove('cur');
    pos = pos < 0 ? (step < 0 ? hits.length - 1 : 0) : (pos + step + hits.length) % hits.length;
    hits[pos].classList.add('cur');
    hits[pos].scrollIntoView({behavior: 'smooth', block: 'center'});
  }
  q.addEventListener('input', apply);
  q.addEventListener('keydown', function (e) {
    if (e.key === 'Enter') { e.preventDefault(); go(e.shiftKey ? -1 : 1); }
    if (e.key === 'Escape') { q.value = ''; apply(); }
  });
  document.getElementById('next').addEventListener('click', function () { go(1); });
  document.getElementById('prev').addEventListener('click', function () { go(-1); });
  document.getElementById('clear').addEventListener('click', function () { q.value = ''; apply(); q.focus(); });
  document.addEventListener('click', function (e) {
    var g = e.target.closest ? e.target.closest('[data-sig]') : null;
    if (!g) return;
    q.value = 'addr:' + g.getAttribute('data-sig');
    apply();
    if (hits.length) { pos = -1; go(1); }
  });
  document.addEventListener('keydown', function (e) {
    if (e.key === '/' && document.activeElement !== q) { e.preventDefault(); q.focus(); }
  });
  if (location.hash.length > 1 && !/^#[sr]\d+$/.test(location.hash)) {
    try { q.value = decodeURIComponent(location.hash.slice(1)); } catch (_) {}
  }
  apply();
})();
"#;

/// Render the full application page.
pub fn render(p: &Program, file: &str) -> String {
    let mut h = String::with_capacity(2 << 20);
    let name = if p.header.name.is_empty() {
        "CIOPRG"
    } else {
        &p.header.name
    };

    h.push_str("<!doctype html>\n<html lang=\"ru\">\n<head>\n<meta charset=\"utf-8\">\n");
    h.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n");
    let _ = writeln!(h, "<title>{} — лестничная программа</title>", esc(name));
    h.push_str("<style>");
    h.push_str(CSS);
    h.push_str("</style>\n</head>\n<body>\n");

    // ---- header --------------------------------------------------------
    let _ = writeln!(
        h,
        "<header><div class=\"brand\"><div class=\"logo\">CIO</div><div style=\"min-width:0\">\
         <h1>{}</h1><div class=\"sub\">{} · {} · attr {} · key {} · {} цепей · {} инструкций</div></div></div>",
        esc(name),
        esc(file),
        esc(if p.header.cioap.is_empty() { "CIOAP" } else { p.header.cioap.as_str() }),
        esc(&p.header.attr),
        esc(&p.header.key),
        p.rung_count(),
        p.instr_count()
    );
    h.push_str(
        "<div class=\"find\"><input id=\"q\" type=\"search\" autocomplete=\"off\" \
         placeholder=\"Поиск: #70025, MOV, M007, 65535…\">\
         <span class=\"cnt\" id=\"cnt\"></span>\
         <button id=\"prev\" title=\"Предыдущее (Shift+Enter)\">&#8593;</button>\
         <button id=\"next\" title=\"Следующее (Enter)\">&#8595;</button>\
         <button id=\"clear\" title=\"Сбросить (Esc)\">&#10005;</button></div></header>\n",
    );

    // ---- sidebar -------------------------------------------------------
    h.push_str("<div class=\"shell\"><aside><h3>Секции</h3>");
    for (i, sec) in p.sections.iter().enumerate() {
        let _ = writeln!(
            h,
            "<a href=\"#s{}\"><b>{}</b><span>{}</span></a>",
            i + 1,
            esc(&sec.title),
            if sec.rungs.is_empty() {
                "—".to_string()
            } else {
                sec.rungs.len().to_string()
            }
        );
    }
    h.push_str("<h3>Обозначения</h3><div class=\"legend\">");
    h.push_str("<div><i>—| |—</i>НО контакт</div>");
    h.push_str("<div><i>—|/|—</i>НЗ контакт</div>");
    h.push_str("<div><i>—( )—</i>катушка</div>");
    h.push_str("<div><i>[ MOV ]</i>блок</div>");
    h.push_str("</div>");
    h.push_str("<h3>Статистика</h3><div class=\"legend\">");
    let contacts: usize = p.rungs().filter_map(|r| r.cond.as_ref()).map(|e| e.count_contacts()).sum();
    let coils = p.rungs().flat_map(|r| r.outputs()).filter(|o| matches!(o, Out::Coil { .. })).count();
    let boxes = p.rungs().flat_map(|r| r.outputs()).filter(|o| matches!(o, Out::Func { .. })).count();
    let _ = write!(
        h,
        "<div><i>конт.</i>{}</div><div><i>катуш.</i>{}</div><div><i>блоков</i>{}</div>",
        contacts, coils, boxes
    );
    h.push_str("</div><h3>Подсказки</h3><div class=\"legend\" style=\"font-family:inherit\">");
    h.push_str("<div>Клик по адресу — поиск всех цепей с ним.</div>");
    h.push_str("<div><kbd>/</kbd> — фокус в поиск, <kbd>Enter</kbd> — далее.</div>");
    h.push_str("</div></aside><main>");

    // ---- diagnostics ---------------------------------------------------
    let index = crate::signals::Index::build(p);
    let mut addresses = vec![std::collections::BTreeSet::<String>::new();p.rung_count()+1];
    let mut reads = addresses.clone();
    let mut writes = addresses.clone();
    for signal in index.iter() {
        // Signal.addr preserves display spelling (M001, W#30010).
        // HTML matching must use the same canonical key as Index::get.
        let key = crate::signals::normalize(&signal.addr);
        for usage in &signal.uses {
            addresses[usage.rung].insert(key.clone());
            if matches!(usage.role,crate::instr::Role::Read|crate::instr::Role::ReadWrite) { reads[usage.rung].insert(key.clone()); }
            if matches!(usage.role,crate::instr::Role::Write|crate::instr::Role::ReadWrite) { writes[usage.rung].insert(key.clone()); }
        }
    }
    let keys = index.iter().filter(|s|s.kind==crate::signals::Kind::Bit).map(|s|crate::signals::normalize(&s.addr)).collect::<Vec<_>>().join(" ");
    let ops = crate::instr::all().iter().map(|i|i.op).collect::<Vec<_>>().join(" ");
    let _=writeln!(h,"<div id=\"search-index\" hidden data-bits=\"{}\" data-known=\"{}\"></div>",esc(&keys),esc(&ops));
    let diagnostics: Vec<&String> = p.warnings.iter().chain(index.warnings.iter()).collect();
    if !diagnostics.is_empty() {
        let _ = writeln!(
            h,
            "<div class=\"warn\"><b>НЕПОДТВЕРЖДЁННЫЙ АНАЛИЗ — замечания ({}):</b><ul>",
            diagnostics.len()
        );
        for w in diagnostics.iter().take(20) {
            let _ = writeln!(h, "<li>{}</li>", esc(w));
        }
        if diagnostics.len() > 20 {
            let _ = writeln!(h, "<li>… ещё {}</li>", diagnostics.len() - 20);
        }
        h.push_str("</ul></div>");
    }

    // ---- rungs ---------------------------------------------------------
    let mut global = 0usize;
    for (si, sec) in p.sections.iter().enumerate() {
        let _ = writeln!(
            h,
            "<section class=\"sec\" id=\"s{}\"><h2>{} <span>{}</span></h2>",
            si + 1,
            esc(&sec.title),
            if sec.rungs.is_empty() {
                "нет цепей".to_string()
            } else {
                let last = sec.rungs.last().map(|r| r.instrs.last().map(|i| i.line).unwrap_or(r.line)).unwrap_or(sec.line);
                format!("{} цепей · стр. {}–{}", sec.rungs.len(), sec.line, last)
            }
        );
        for r in &sec.rungs {
            global += 1;
            let svg = rung_svg(r);
            let _ = writeln!(
                h,
                "<article class=\"rung\" id=\"r{}\" data-text=\"{}\" data-addr=\"{}\" data-read=\"{}\" data-write=\"{}\" data-op=\"{}\">",
                global,
                esc(&r.search_text()),
                esc(&addresses[global].iter().cloned().collect::<Vec<_>>().join(" ")),
                esc(&reads[global].iter().cloned().collect::<Vec<_>>().join(" ")),
                esc(&writes[global].iter().cloned().collect::<Vec<_>>().join(" ")),
                esc(&r.instrs.iter().map(|i|i.op.as_str()).chain(r.outputs().filter(|o|o.op()=="GRP").map(|_|"GRP")).collect::<Vec<_>>().join(" "))
            );
            let _ = writeln!(
                h,
                "<div class=\"rn\"><span class=\"no\">{}</span><span>стр.&nbsp;{}</span></div>",
                r.index, r.line
            );
            h.push_str("<div class=\"dia\">");
            h.push_str(&svg);
            h.push_str("</div>");
            if !r.notes.is_empty() {
                let _ = writeln!(
                    h,
                    "<div class=\"note\" style=\"grid-column:2\">{}</div>",
                    esc(&r.notes.join(" "))
                );
            }
            let _ = writeln!(
                h,
                "<details class=\"raw\"><summary>инструкции</summary><pre>{}</pre></details>",
                esc(&r.text())
            );
            h.push_str("</article>");
        }
        if sec.rungs.is_empty() {
            h.push_str("<p class=\"empty\">секция пуста</p>");
        }
        h.push_str("</section>");
    }

    // ---- footer / script ----------------------------------------------
    let _ = writeln!(
        h,
        "<p class=\"empty\" style=\"margin-top:18px\">Сформировано cioprg-ladder. Источник: {}</p>",
        esc(file)
    );
    h.push_str("</main></div>\n<script>");
    h.push_str(JS);
    h.push_str("</script>\n</body>\n</html>\n");
    h
}
