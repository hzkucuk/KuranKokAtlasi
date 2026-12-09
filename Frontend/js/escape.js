/** Kur'an-ı Kerim Kök Atlası — HTML kacis yardimcilari (XSS korumasi) */

function esc(s) {
    if (s === null || s === undefined) return '';
    return String(s).replace(/[&<>"']/g, function(c) {
        return c === '&' ? '&amp;' : c === '<' ? '&lt;' : c === '>' ? '&gt;' : c === '"' ? '&quot;' : '&#39;';
    });
}

// Kucuk izin listesi ile HTML temizleme (WYSIWYG not govdesi vb.)
var _SAN_TAGS = { A:1, B:1, I:1, U:1, S:1, EM:1, STRONG:1, BR:1, P:1, UL:1, OL:1, LI:1, H1:1, H2:1, H3:1, BLOCKQUOTE:1, CODE:1, STRIKE:1, DEL:1, DIV:1, SPAN:1 };
function sanitizeHtml(html) {
    var tpl = document.createElement('template');
    tpl.innerHTML = String(html == null ? '' : html);
    (function walk(node) {
        var kids = Array.prototype.slice.call(node.childNodes);
        for (var i = 0; i < kids.length; i++) {
            var k = kids[i];
            if (k.nodeType === 3) continue;
            if (k.nodeType !== 1 || !_SAN_TAGS[k.tagName]) { node.removeChild(k); continue; }
            var attrs = Array.prototype.slice.call(k.attributes);
            for (var j = 0; j < attrs.length; j++) {
                var n = attrs[j].name.toLowerCase();
                if (k.tagName === 'A' && n === 'href') {
                    var h = attrs[j].value.replace(/[\s\u0000-\u001f]/g, '').toLowerCase();
                    if (!/^(https?:|mailto:|#|\/)/.test(h)) k.removeAttribute(attrs[j].name);
                } else if (!(n === 'dir' || n === 'title')) {
                    k.removeAttribute(attrs[j].name);
                }
            }
            if (k.tagName === 'A') { k.setAttribute('target', '_blank'); k.setAttribute('rel', 'noopener noreferrer'); }
            walk(k);
        }
    })(tpl.content);
    return tpl.innerHTML;
}

// Inline onclick='fn(\'...\')' icindeki JS string degerleri icin: JS kacisi + HTML nitelik kacisi
function escJs(s) {
    return esc(String(s == null ? '' : s).replace(/\\/g, '\\\\').replace(/'/g, "\\'").replace(/\r/g, '\\r').replace(/\n/g, '\\n').replace(/\u2028/g, '\\u2028').replace(/\u2029/g, '\\u2029'));
}
