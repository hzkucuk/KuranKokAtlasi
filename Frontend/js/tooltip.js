var clampTooltip = (tooltip, x, y) => {
    var tw = tooltip.offsetWidth; var th = tooltip.offsetHeight;
    var vw = window.innerWidth; var vh = window.innerHeight;
    var tx = x + 25; var ty = y + 25;
    if (tx + tw > vw - 16) tx = vw - tw - 16;
    if (ty + th > vh - 16) ty = vh - th - 16;
    if (tx < 16) tx = 16; if (ty < 16) ty = 16;
    tooltip.style.left = tx + 'px'; tooltip.style.top = ty + 'px';
};

var buildTooltipContent = (n, showCloseBtn) => {
    var highlightedText = highlightArabicText(n.text, n.roots);
    var rootsHtml = (n.roots || []).map((r, ri) => {
        var color = getRootCSSColor(r, ri);
        var info = getRootInfo(r);
        var meaning = info ? info.meaning : '';
        return `
            <div class="mini-root-tag" onclick="toggleRootDetail('${escJs(r)}', this)" style="color: ${color}; border-color: ${color.replace('hsl', 'hsla').replace(')', ', 0.4)')}">
                <span class="text-[18px] font-bold">${esc(r)}</span>
                <span class="mini-root-pron">${esc(getRootPron(r))}</span>
                ${meaning ? `<span class="mini-root-meaning">${esc(meaning)}</span>` : ''}
            </div>`;
    }).join('');
    var closeBtn = showCloseBtn ? `<button class="tt-close" onclick="event.stopPropagation(); closeHudTooltip()" style="position:absolute;top:10px;right:10px;width:28px;height:28px;border-radius:50%;border:1px solid rgba(255,255,255,0.15);background:rgba(255,255,255,0.05);color:#94a3b8;cursor:pointer;display:flex;align-items:center;justify-content:center;font-size:14px;transition:all 0.2s;z-index:10;" onmouseenter="this.style.color='#fff';this.style.borderColor='#00f2ff';this.style.background='rgba(0,242,255,0.15)'" onmouseleave="this.style.color='#94a3b8';this.style.borderColor='rgba(255,255,255,0.15)';this.style.background='rgba(255,255,255,0.05)'">✕</button>` : '';
    return `
        ${closeBtn}
        <div class='tooltip-header'><span class='text-[10px] font-black text-cyan-400 uppercase tracking-widest italic'>${esc(getSurahTR(n.id))} ${esc(n.id.split(':')[1])}</span></div>
        <p class='text-right arabic-text text-xl text-white mb-2' dir='rtl' style='word-break:break-word;overflow-wrap:break-word;'>${highlightedText}</p>
        <div class="flex flex-wrap gap-1 mb-1">
            ${rootsHtml}
        </div>
        <div id="root-detail-container"></div>
        <div class='h-px w-full bg-cyan-400/20 my-3'></div>
        <p class='text-[13px] leading-relaxed text-slate-300 italic' style='word-break:break-word;overflow-wrap:break-word;'>${esc(n.translation)}</p>
    `;
};

var showTooltip = (n, x, y) => {
    var tooltip = document.getElementById('tooltip');
    _cancelTooltipHide();
    // Aynı yıldız: kutu yerinde kalır (fareyi takip ederse kutuya ulaşılamaz)
    if (lastHoveredId === n.id) return;
    if (hudTooltipPinned) return;   // sabitlenmiş kutu başka yıldızın üstünden geçerken değişmez
    lastHoveredId = n.id;
    tooltip.innerHTML = buildTooltipContent(n, false);
    tooltip.style.display = 'block';
    tooltip.style.pointerEvents = 'auto';
    clampTooltip(tooltip, x, y);
};

var showHudItemTooltip = (n) => {
    var tooltip = document.getElementById('tooltip');
    var hudPanel = document.getElementById('hud-panel');
    if (lastHoveredId === n.id && hudTooltipPinned) return;
    hudTooltipPinned = true;
    lastHoveredId = n.id;
    tooltip.innerHTML = buildTooltipContent(n, true);
    tooltip.style.display = 'block';
    tooltip.style.pointerEvents = 'auto';
    var hr = hudPanel.getBoundingClientRect();
    var vw = window.innerWidth;
    var vh = window.innerHeight;
    var tx, ty;
    if (hr.right + 440 < vw) {
        tx = hr.right + 12;
    } else if (hr.left > 440) {
        tx = hr.left - tooltip.offsetWidth - 12;
    } else {
        tx = Math.max(16, (vw - 420) / 2);
    }
    ty = hr.top + 60;
    var th = tooltip.offsetHeight;
    if (ty + th > vh - 16) ty = vh - th - 16;
    if (ty < 16) ty = 16;
    if (tx < 16) tx = 16;
    tooltip.style.left = tx + 'px';
    tooltip.style.top = ty + 'px';
};
window.showHudItemTooltip = showHudItemTooltip;

var showLineTooltip = (pair, x, y) => {
    var tooltip = document.getElementById('tooltip');
    _cancelTooltipHide();
    if (hudTooltipPinned || lastHoveredId === 'line_' + pair.n1 + '_' + pair.n2) return;   // yerinde kalsın
    var rootColor = getRootCSSColor(pair.root);
    var rootPron = getRootPron(pair.root);
    var s1 = pair.n1.split(':'); var s2 = pair.n2.split(':');
    var name1 = `${surahNamesTR[s1[0]]} ${s1[0]}:${s1[1]}`;
    var name2 = `${surahNamesTR[s2[0]]} ${s2[0]}:${s2[1]}`;
    // Kameraya yakın olan node = bulunduğun yer, uzak olan = gidilecek yer
    var nd1 = nodes.find(nd => nd.id === pair.n1);
    var nd2 = nodes.find(nd => nd.id === pair.n2);
    var farId, farName, nearName;
    if (nd1 && nd2) {
        var d1 = camera.position.distanceToSquared(new THREE.Vector3(nd1.x, nd1.y, nd1.z));
        var d2 = camera.position.distanceToSquared(new THREE.Vector3(nd2.x, nd2.y, nd2.z));
        if (d1 <= d2) { farId = pair.n2; farName = name2; nearName = name1; }
        else { farId = pair.n1; farName = name1; nearName = name2; }
    } else { farId = pair.n2; farName = name2; nearName = name1; }
    lastHoveredId = 'line_' + pair.n1 + '_' + pair.n2;
    var rootInfo = getRootInfo(pair.root);
    var rootMeaning = rootInfo ? rootInfo.meaning : '';
    tooltip.innerHTML = `
        <div style="font-size:11px;font-weight:900;color:#00f2ff;text-transform:uppercase;letter-spacing:0.15em;margin-bottom:8px;">${t('tooltip.rootConnection')}</div>
        <div style="display:flex;align-items:center;gap:8px;margin-bottom:4px;">
            <span style="color:${rootColor};font-size:20px;font-weight:bold;">${esc(pair.root)}</span>
            <span style="color:${rootColor};font-size:12px;opacity:0.7;">${esc(rootPron)}</span>
        </div>
        ${rootMeaning ? `<div style="font-size:11px;color:#94a3b8;margin-bottom:10px;font-style:italic;">${esc(rootMeaning)}${rootInfo.count ? ' · ' + t('tooltip.inQuran', {count: rootInfo.count}) : ''}</div>` : ''}
        <div style="font-size:10px;color:#64748b;margin-bottom:6px;">📍 ${esc(nearName)}</div>
        <div onclick="closeHudTooltip();warpToId('${escJs(farId)}')" style="display:flex;align-items:center;gap:8px;padding:10px 14px;background:rgba(0,242,255,0.08);border:1px solid rgba(0,242,255,0.2);border-radius:8px;cursor:pointer;transition:background 0.2s;" onmouseenter="this.style.background='rgba(0,242,255,0.2)'" onmouseleave="this.style.background='rgba(0,242,255,0.08)'"><span style="color:#00f2ff;font-size:8px;">⬤</span><span style="color:#e2e8f0;font-size:13px;font-weight:600;">→ ${esc(farName)}</span></div>`;
    tooltip.style.display = 'block';
    tooltip.style.pointerEvents = 'auto';
    clampTooltip(tooltip, x, y);
};

var hideTooltip = () => { if (hudTooltipPinned) return; var t = document.getElementById('tooltip'); t.style.display = 'none'; t.style.pointerEvents = 'none'; lastHoveredId = null; clearTimeout(hoverTimeout); };
window.hideTooltip = hideTooltip;

var closeHudTooltip = () => { _cancelTooltipHide(); hudTooltipPinned = false; var t = document.getElementById('tooltip'); t.style.display = 'none'; t.style.pointerEvents = 'none'; lastHoveredId = null; clearTimeout(hoverTimeout); };
window.closeHudTooltip = closeHudTooltip;

var toggleRootDetail = (root, el) => {
    var container = document.getElementById('root-detail-container');
    if (!container) return;
    if (container.dataset.activeRoot === root) { container.innerHTML = ''; container.dataset.activeRoot = ''; return; }
    container.dataset.activeRoot = root;
    var info = getRootInfo(root);
    if (!info) { container.innerHTML = `<div class="root-detail-panel"><span style="color:#64748b;font-size:11px;">${t('tooltip.noRootInfo')}</span></div>`; return; }
    var color = el ? el.style.color || getRootCSSColor(root) : getRootCSSColor(root);
    var derivedHtml = (info.derived || []).map(d => `
        <div class="root-derived-item">
            <span class="root-derived-word" style="color:${color}">${esc(d.word)}</span>
            <span class="root-derived-meaning">${esc(d.meaning)}</span>
        </div>`).join('');
    container.innerHTML = `
        <div class="root-detail-panel" style="border-color:${color.replace('hsl','hsla').replace(')',', 0.15)')}">
            <div class="root-detail-title" style="color:${color}">${esc(root)} · ${esc(info.meaning || '')}</div>
            ${info.meaning_ar ? `<div style="font-size:13px;color:#e2e8f0;direction:rtl;margin-bottom:6px;">${esc(info.meaning_ar)}</div>` : ''}
            ${info.count ? `<div style="font-size:10px;color:#64748b;margin-bottom:8px;">${t('tooltip.inQuranCount', {count: info.count})}</div>` : ''}
            ${derivedHtml ? `<div style="font-size:10px;font-weight:700;color:#00f2ff;margin-bottom:4px;letter-spacing:0.08em;">${t('tooltip.derivedWords')}</div>${derivedHtml}` : ''}
        </div>`;
};
window.toggleRootDetail = toggleRootDetail;

var toggleHudRootDetail = (root, el) => {
    // Seçilen kökün takımyıldızı çizilsin (fx.js)
    if (typeof fxPickRoot === 'function' && el && el.closest('#hud-roots')) fxPickRoot(root);
    // Aynı köke tekrar tıklandıysa kapat
    var activePanel = document.querySelector('.hud-root-detail-panel');
    if (activePanel && activePanel.dataset.root === root) {
        activePanel.remove();
        return;
    }
    // Önceki açık panelleri kapat
    document.querySelectorAll('.hud-root-detail-panel').forEach(p => p.remove());

    var info = getRootInfo(root);
    var color = el ? el.style.color || getRootCSSColor(root) : getRootCSSColor(root);
    var panel = document.createElement('div');
    panel.className = 'hud-root-detail-panel';
    panel.dataset.root = root;
    panel.style.borderColor = color.replace('hsl','hsla').replace(')',', 0.2)');

    if (!info) {
        panel.innerHTML = `<span style="color:#64748b;font-size:11px;">${t('tooltip.noRootInfo')}</span>`;
    } else {
        var derivedHtml = (info.derived || []).map(d => `
            <div class="root-derived-item">
                <span class="root-derived-word" style="color:${color}">${esc(d.word)}</span>
                <span class="root-derived-meaning">${esc(d.meaning)}</span>
            </div>`).join('');
        panel.innerHTML = `
            <div class="root-detail-title" style="color:${color}">${esc(root)} · ${esc(info.meaning || '')}</div>
            ${info.meaning_ar ? `<div style="font-size:14px;color:#e2e8f0;direction:rtl;margin-bottom:6px;">${esc(info.meaning_ar)}</div>` : ''}
            ${info.count ? `<div style="font-size:10px;color:#64748b;margin-bottom:8px;">${t('tooltip.inQuranCount', {count: info.count})}</div>` : ''}
            ${derivedHtml ? `<div style="font-size:10px;font-weight:700;color:#00f2ff;margin-bottom:4px;letter-spacing:0.08em;">${t('tooltip.derivedWords')}</div>${derivedHtml}` : ''}`;
    }

    // Kartın içine ekle (liste) veya köklerin hemen altına (ana badge)
    var card = el.closest('.ayah-list-item');
    if (card) {
        card.appendChild(panel);
    } else {
        var rootsCont = el.closest('#hud-roots') || document.getElementById('hud-roots');
        if (rootsCont) {
            // Önceki panel varsa köklerin hemen altında, yeni panel onun yerine geçer
            rootsCont.after(panel);
        }
    }
};
window.toggleHudRootDetail = toggleHudRootDetail;

// --- Kutuya ulaşma payı, sabitleme, taşıma, ekrana sığdırma ---
var _ttHideTimer = null;
var _cancelTooltipHide = () => { if (_ttHideTimer) { clearTimeout(_ttHideTimer); _ttHideTimer = null; } };
// Fare yıldızdan kutuya giderken boşluktan geçer: hemen değil, kısa bir süre sonra gizle
var scheduleHideTooltip = () => {
    var t = document.getElementById('tooltip');
    if (!t || hudTooltipPinned || t.style.display === 'none' || _ttHideTimer) return;
    _ttHideTimer = setTimeout(() => {
        _ttHideTimer = null;
        if (!t.matches(':hover')) hideTooltip();
    }, 700);
};
window.scheduleHideTooltip = scheduleHideTooltip;

var _keepTooltipInView = (t) => {
    if (!t || t.style.display === 'none') return;
    var r = t.getBoundingClientRect(), vw = window.innerWidth, vh = window.innerHeight;
    var left = r.left, top = r.top;
    if (r.right > vw - 16) left = Math.max(16, vw - r.width - 16);
    if (r.bottom > vh - 16) top = Math.max(16, vh - r.height - 16);
    if (left !== r.left) t.style.left = left + 'px';
    if (top !== r.top) t.style.top = top + 'px';
};

var _pinTooltip = (t) => {
    _cancelTooltipHide();
    hudTooltipPinned = true;
    if (!t.querySelector('.tt-close')) {
        var b = document.createElement('button');
        b.className = 'tt-close';
        b.textContent = '✕';
        b.title = 'Kapat (Esc)';
        b.setAttribute('style', 'position:sticky;top:0;float:right;margin:-8px -8px 0 8px;width:28px;height:28px;border-radius:50%;border:1px solid rgba(0,242,255,0.4);background:rgba(0,10,20,0.9);color:#e2e8f0;cursor:pointer;z-index:10;');
        b.onclick = (e) => { e.stopPropagation(); closeHudTooltip(); };
        t.insertBefore(b, t.firstChild);
    }
};

(function () {
    var t = document.getElementById('tooltip');
    if (!t) return;
    t.addEventListener('mouseenter', _cancelTooltipHide);
    t.addEventListener('mouseleave', scheduleHideTooltip);
    // İçerik değişip kutu büyüyünce (kök ayrıntısı açılınca) ekranın içine geri çek
    if (window.ResizeObserver) new ResizeObserver(() => _keepTooltipInView(t)).observe(t);
    // İçine tıklayınca sabitlenir; boş yerinden tutup sürüklenir
    var drag = null;
    t.addEventListener('pointerdown', (e) => {
        _pinTooltip(t);
        if (e.target.closest('[onclick], button, a, input, .mini-root-tag')) return;
        if (e.offsetX > t.clientWidth) return;   // kaydırma çubuğu
        var r = t.getBoundingClientRect();
        drag = { dx: e.clientX - r.left, dy: e.clientY - r.top };
        t.style.cursor = 'grabbing';
        e.preventDefault();
    });
    window.addEventListener('pointermove', (e) => {
        if (!drag) return;
        t.style.left = (e.clientX - drag.dx) + 'px';
        t.style.top = (e.clientY - drag.dy) + 'px';
    });
    var endDrag = () => {
        if (!drag) return;
        drag = null;
        t.style.cursor = '';
        _keepTooltipInView(t);
    };
    window.addEventListener('pointerup', endDrag);
    window.addEventListener('pointercancel', endDrag);   // dokunmatikte kaydırma başlayınca 'pointerup' gelmez
    document.addEventListener('keydown', (e) => {
        if (e.key === 'Escape' && t.style.display !== 'none') closeHudTooltip();
    });
})();
