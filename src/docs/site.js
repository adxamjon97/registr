// The site works without this file, too; with it: colours, search, copy, answers of examples.
(() => {
const own = document.currentScript, root = document.documentElement, $ = i => document.getElementById(i), all = (s, f) => document.querySelectorAll(s).forEach(f);
const kept = k => { try { return localStorage.getItem(k) } catch { return null } }, keep = (k, v) => { try { localStorage.setItem(k, v) } catch {} };
root.classList.add('js');
root.dataset.theme = kept('theme') || (matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light');
if (own.dataset.root) {
    const wish = [kept('lang'), ...(navigator.languages || [])].map(l => (l || '').slice(0, 2)).find(l => ['uz', 'ru', 'en'].includes(l)) || 'uz';
    location.replace(wish + '/index.html');
    return;
}
const lang = own.dataset.lang, up = own.dataset.up;
// letters of the three alphabets as people type them: ş is sh, ö is o; `at` finds the letter of the text again
const like = { 'ё': 'е', 'ş': 'sh', 'ç': 'ch', 'ö': 'o', 'ğ': 'g', "'": '', 'ʻ': '', 'ʼ': '', '’': '', '‘': '' };
const fold = t => { let o = ''; for (const c of t.toLowerCase()) o += like[c] ?? c; return o };
const spread = t => { let o = '', at = []; [...t].forEach((c, k) => { const f = fold(c); for (const x of f) { o += x; at.push(k) } }); return [o, at] };
let items = null, sel = 0, was = null, waits = false;
const ready = () => {
    if (!items && window.registrIndex) items = window.registrIndex.map(x => [x, fold(x[1]), fold(x[2] + ' ' + x[4])]);
    return items;
};
const load = () => { if (ready() || waits) return; waits = true; const s = document.createElement('script'); s.src = `${up}../search.${lang}.js`; s.onload = () => { ready(); find() }; s.onerror = () => { waits = false }; document.head.append(s) };
// 0 the same name, .4 the same name of a method, 1 its beginning, 2 a word of it, 3 inside of it, 4 only the text
const rank = (x, q, words) => {
    const t = x[1];
    if (t.split(' / ').includes(q)) return 0;
    if ((t + ' ').includes('.' + q + ' ')) return .4;
    if (t.startsWith(q) || t.includes(' / ' + q)) return 1;
    const k = t.indexOf(q);
    if (k > 0) return /[\s.(«"]/.test(t[k - 1]) ? 2 : 3;
    return words.every(w => t.includes(w)) ? 3 : words.every(w => t.includes(w) || x[2].includes(w)) ? (words.some(w => t.includes(w)) ? 4 : 5) : 9;
};
const search = text => {
    const q = fold(text.trim()).replace(/[()]/g, ''), words = q.split(/\s+/).filter(Boolean);
    if (!ready()) return [];
    if (!q) return items.slice(0, 8).map(x => x[0]);
    const found = [];
    items.forEach((x, k) => { const r = rank(x, q, words); if (r < 9) found.push([r * 1e6 + (x[0][3].includes('#') ? 5e5 : 0) + (r < 4 ? x[1].length * 1e3 : 0) + Math.min(k, 999), x[0]]) });
    return found.sort((a, b) => a[0] - b[0]).slice(0, 12).map(x => x[1]);
};
window.registrSearch = search;
const icon = n => { const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg'), u = document.createElementNS('http://www.w3.org/2000/svg', 'use'); s.setAttribute('class', 'i'); s.setAttribute('aria-hidden', 'true'); u.setAttribute('href', '#i-' + n); s.append(u); return s };
const make = (tag, text) => { const e = document.createElement(tag); if (text) e.textContent = text; return e };
const marked = (text, q) => {
    const [f, at] = spread(text), k = q ? f.indexOf(q) : -1, o = make('span');
    if (k < 0) { o.append(text); return o }
    const c = [...text], from = at[k], to = at[k + q.length - 1] + 1;
    o.append(c.slice(0, from).join(''), make('mark', c.slice(from, to).join('')), c.slice(to).join(''));
    return o;
};
const choose = k => { const r = $('rs').children; if (!r.length) return; sel = (k + r.length) % r.length; [...r].forEach((x, i) => { x.classList.toggle('on', i == sel); x.setAttribute('aria-selected', i == sel) }); r[sel].scrollIntoView({ block: 'nearest' }); $('q').setAttribute('aria-activedescendant', r[sel].id) };
const find = () => {
    if ($('dl').hidden) return;
    const text = $('q').value.trim(), r = search(text), none = items && !r.length;
    $('rs').replaceChildren(...r.map((x, k) => { const a = make('a'), s = marked(x[1], fold(text)); a.className = 'r'; a.id = 'r' + k; a.role = 'option'; a.tabIndex = -1; a.href = up + x[3]; if (x[2]) s.append(make('small', x[2].length > 130 ? x[2].slice(0, 128) + '…' : x[2])); a.append(icon(x[0]), s); return a }));
    $('no').hidden = !none;
    $('no').textContent = none ? $('no').dataset.t.replace('{q}', () => text) : '';
    $('q').removeAttribute('aria-activedescendant');
    choose(0);
};
const close = () => { if ($('dl').hidden) return; $('dl').hidden = true; was?.focus() };
const open = () => { was = document.activeElement; $('dl').hidden = false; $('q').value = ''; load(); find(); $('q').focus() };
const copy = async t => { try { await navigator.clipboard.writeText(t) } catch { const e = make('textarea', t); document.body.append(e); e.select(); document.execCommand('copy'); e.remove() } };
document.addEventListener('DOMContentLoaded', () => {
    all('[data-s]', b => { b.onclick = open; b.onpointerenter = load });
    all('[data-c]', b => b.onclick = async () => { await copy(b.closest('.cd').querySelector('pre').textContent); const s = b.lastElementChild, t = s.textContent; if (t == $('cp').textContent) return; s.textContent = $('cp').textContent; setTimeout(() => s.textContent = t, 2000) });
    all('[data-r]', b => b.onclick = () => { const on = b.closest('.cd').querySelector('.out').classList.toggle('open'); b.setAttribute('aria-expanded', on) });
    all('[data-t]:not(#no)', b => b.onclick = () => { b.textContent = b.dataset.t });
    $('mt').onclick = () => { const on = $('sd').classList.toggle('op'); $('mt').setAttribute('aria-expanded', on) };
    $('th').onclick = () => { root.dataset.theme = root.dataset.theme == 'light' ? 'dark' : 'light'; keep('theme', root.dataset.theme) };
    all('.lng', s => { [...s.options].forEach(o => o.selected = o.defaultSelected); s.onchange = () => { keep('lang', s.selectedOptions[0].lang); location.href = s.value + location.hash } });
    $('q').oninput = find;
    $('dl').onclick = e => { if (e.target == $('dl') || e.target.closest('.r')) close() };
    // the line of this page is seen in a long panel
    // the list of standards: only important ones, only those that are checked by themselves
    all('.chips button', b => b.onclick = () => {
        all('.chips button', x => x.setAttribute('aria-pressed', x == b));
        all('.ls a', x => x.hidden = b.dataset.f != 'all' && !x.dataset.w.split(' ').includes(b.dataset.f));
        all('.ls', x => { x.hidden = !x.querySelector('a:not([hidden])'); x.previousElementSibling.hidden = x.hidden });
    });
    const on = document.querySelector('.sd .on'); if (on && $('sd').scrollHeight > $('sd').clientHeight) $('sd').scrollTop = on.offsetTop - $('sd').clientHeight / 3;
});
addEventListener('keydown', e => {
    if ((e.ctrlKey || e.metaKey) && !e.shiftKey && !e.altKey && e.code == 'KeyK') { e.preventDefault(); if ($('dl').hidden) open(); return }
    if ($('dl').hidden || e.isComposing) return;
    if (e.key == 'Escape') { e.preventDefault(); close() }
    if (e.key == 'Tab') { e.preventDefault(); $('q').focus() }
    if (e.key == 'ArrowDown') { e.preventDefault(); choose(sel + 1) }
    if (e.key == 'ArrowUp') { e.preventDefault(); choose(sel - 1) }
    if (e.key == 'Enter') { e.preventDefault(); $('rs').children[sel]?.click() }
});
// a page kept by the browser comes back without an open search
addEventListener('pageshow', e => { if (e.persisted) $('dl').hidden = true });
})();
