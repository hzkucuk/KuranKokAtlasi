/** Kur'an-ı Kerim Kök Atlası — Partikül efektleri
 *  Kök akışı (ışınlarda akan parçacıklar), kök takımyıldızı, imleç ağı, Nüzul Sarmalı dönüşü.
 *  Her biri 🌌 menüsünden açılıp kapanır; "Efekt hızı" akışı, takımyıldızın çizilişini ve dönüşü birlikte ölçekler.
 *  Her karede warp.js animate → fxUpdate(dt, elapsed) çağrılır. */

// Aç/kapa durumu (kalıcı: localStorage sgx_fx_*)
var FX = { flow: true, constel: true, cursor: false, rotate: true, speed: 1 };

// ═══ İNCE AYAR (tek yer) ═══
var FX_TUNE = {
    speedMin: 0.25, speedMax: 3,
    // Kök akışı
    flowPerBeam: 8,       // ışın başına parçacık
    flowMaxBeams: 48,     // en çok bu kadar ışın parçacık taşır
    flowRate: 0.22,       // 1× hızda saniyede kat edilen yol oranı (≈4,5 sn'de bir tur)
    flowSize: 4,          // parçacık boyu (px)
    // Kök takımyıldızı
    constelMax: 150,      // en çok bu kadar ayet (kök daha kalabalıksa seçili ayetin Mushaf'taki en yakınları)
    constelRate: 14,      // 1× hızda saniyede çizilen bağ
    constelSize: 5,       // yıldız noktası (px)
    constelLine: 0.3,     // çizgi opaklığı
    // İmleç ağı
    cursorRadius: 170,    // imleç çevresi (px)
    cursorAnchorPx: 46,   // imlece en yakın ayet en çok bu kadar uzakta olabilir (px)
    cursorMax: 40,        // en çok bağ
    cursorEvery: 0.07,    // yeniden hesap aralığı (sn)
    // Nüzul Sarmalı dönüşü: seçili yıldız bu mesafeden yakındaysa kamera onunla birlikte taşınır
    followDist: 60000
};

(function () {
    try {
        ['flow', 'constel', 'cursor', 'rotate'].forEach(function (k) {
            var v = localStorage.getItem('sgx_fx_' + k);
            if (v === '1' || v === '0') FX[k] = v === '1';
        });
        var s = parseFloat(localStorage.getItem('sgx_fx_speed'));
        if (isFinite(s)) FX.speed = Math.max(FX_TUNE.speedMin, Math.min(FX_TUNE.speedMax, s));
    } catch (e) {}
})();

var _fx = {
    nodes: null, idx: new Map(),
    flow: null, flowHL: undefined, flowPhase: 0,
    con: null, conSel: null, conRoot: null, pickRoot: null,
    cur: null, curA: 0, curAcc: 0, curKey: [], mx: 0, my: 0, mOn: false,
    helix: null, tex: null, colors: new Map()
};

// ── Menü ─────────────────────────────────────────────────────
var _syncFxMenu = () => {
    document.querySelectorAll('[data-fx]').forEach(function (b) {
        var on = !!FX[b.dataset.fx];
        b.classList.toggle('active', on);
        b.setAttribute('aria-pressed', on);
    });
    var sl = document.getElementById('fx-speed');
    if (sl && parseFloat(sl.value) !== FX.speed) sl.value = FX.speed;
    var lb = document.getElementById('fx-speed-val');
    if (lb) lb.textContent = FX.speed.toLocaleString(undefined, { maximumFractionDigits: 2 }) + '×';
};
var toggleFx = (k) => {
    if (typeof FX[k] !== 'boolean') return;
    FX[k] = !FX[k];
    try { localStorage.setItem('sgx_fx_' + k, FX[k] ? '1' : '0'); } catch (e) {}
    _syncFxMenu();
};
var setFxSpeed = (v) => {
    v = parseFloat(v);
    if (!isFinite(v)) return;
    FX.speed = Math.max(FX_TUNE.speedMin, Math.min(FX_TUNE.speedMax, v));
    try { localStorage.setItem('sgx_fx_speed', String(FX.speed)); } catch (e) {}
    _syncFxMenu();
};
window.toggleFx = toggleFx;
window.setFxSpeed = setFxSpeed;
_syncFxMenu();
document.addEventListener('DOMContentLoaded', _syncFxMenu);

// ── Ortak yardımcılar ────────────────────────────────────────
var _fxDispose = (o) => {
    if (!o) return;
    scene.remove(o);
    o.traverse(function (c) { if (c.geometry) c.geometry.dispose(); if (c.material) c.material.dispose(); });
};
var _fxNoRay = function () {};
// Yumuşak yuvarlak nokta dokusu (PointsMaterial; logaritmik derinlikle uyumlu)
var _fxDotTex = () => {
    if (_fx.tex) return _fx.tex;
    var c = document.createElement('canvas'); c.width = c.height = 32;
    var g = c.getContext('2d'), gr = g.createRadialGradient(16, 16, 0, 16, 16, 16);
    gr.addColorStop(0, 'rgba(255,255,255,1)'); gr.addColorStop(0.35, 'rgba(255,255,255,0.85)'); gr.addColorStop(1, 'rgba(255,255,255,0)');
    g.fillStyle = gr; g.fillRect(0, 0, 32, 32);
    _fx.tex = new THREE.CanvasTexture(c);
    return _fx.tex;
};
var _fxPoints = (count, size) => {
    var g = new THREE.BufferGeometry();
    g.setAttribute('position', new THREE.BufferAttribute(new Float32Array(count * 3), 3));
    g.setAttribute('color', new THREE.BufferAttribute(new Float32Array(count * 3), 3));
    var p = new THREE.Points(g, new THREE.PointsMaterial({
        size: size, sizeAttenuation: false, map: _fxDotTex(), vertexColors: true,
        transparent: true, depthWrite: false, blending: THREE.AdditiveBlending
    }));
    p.frustumCulled = false; p.raycast = _fxNoRay; p.renderOrder = 4;
    return p;
};
var _fxLines = (vertCount, opacity) => {
    var g = new THREE.BufferGeometry();
    g.setAttribute('position', new THREE.BufferAttribute(new Float32Array(vertCount * 3), 3));
    g.setAttribute('color', new THREE.BufferAttribute(new Float32Array(vertCount * 3), 3));
    var l = new THREE.LineSegments(g, new THREE.LineBasicMaterial({
        vertexColors: true, transparent: true, opacity: opacity, depthWrite: false, blending: THREE.AdditiveBlending
    }));
    l.frustumCulled = false; l.raycast = _fxNoRay; l.renderOrder = 3;
    return l;
};
var _fxRootColor = (root) => {
    var c = _fx.colors.get(root);
    if (!c) { c = new THREE.Color(getRootCSSColor(root)); _fx.colors.set(root, c); }
    return c;
};
var _fxSmooth = (v) => { v = v < 0 ? 0 : v > 1 ? 1 : v; return v * v * (3 - 2 * v); };
// Seçili düğümün güncel sahnedeki karşılığı (yerleşim değişince currentHudNode eski nesneyi gösterebilir)
var _fxSel = () => (currentHudNode && currentHudNode.id !== undefined) ? (_fx.idx.get(currentHudNode.id) || null) : null;

// Sahne verisi yeniden kuruldu (processData): her şey sıfırdan
var _fxOnData = () => {
    _fx.nodes = nodes;
    _fx.idx = new Map();
    for (var i = 0; i < nodes.length; i++) _fx.idx.set(nodes[i].id, nodes[i]);
    _fxDispose(_fx.flow); _fx.flow = null; _fx.flowHL = undefined;
    _fxDispose(_fx.con); _fx.con = null; _fx.conSel = null; _fx.conRoot = null;
    if (_fx.cur) _fx.cur.geometry.setDrawRange(0, 0);
    _fx.curKey = [];
    if (_fx.helix) { _fxDispose(_fx.helix.lines); _fx.helix = null; }
    if (currentLayout === 'nuzul' && nodes.length) _fxHelixInit();
};

// ── #11 Nüzul Sarmalı: iplik çizgileri + eksen çevresinde dönüş ──
var _fxHelixInit = () => {
    var base = new Float32Array(nodes.length * 2);   // dönmemiş y,z (x dönüşte değişmez)
    for (var i = 0; i < nodes.length; i++) { base[i * 2] = nodes[i].y; base[i * 2 + 1] = nodes[i].z; }
    var grp = new THREE.Group(), SEG = 360;
    [0xf2c14e, 0x35d6e6].forEach(function (col, strand) {   // Mekkî iplik altın, Medenî iplik camgöbeği
        var pts = [];
        for (var k = 0; k <= SEG; k++) { var p = nuzulHelixPoint(strand, k / SEG); pts.push(new THREE.Vector3(p.x, p.y, p.z)); }
        var ln = new THREE.Line(new THREE.BufferGeometry().setFromPoints(pts), new THREE.LineBasicMaterial({
            color: col, transparent: true, opacity: 0.22, depthWrite: false, blending: THREE.AdditiveBlending
        }));
        ln.frustumCulled = false; ln.raycast = _fxNoRay;
        grp.add(ln);
    });
    scene.add(grp);
    _fx.helix = { theta: 0, base: base, lines: grp };
};
var _fxHelixStep = (dt, busy) => {
    var h = _fx.helix;
    if (!h) return;
    h.lines.visible = !layoutMorph;   // geçişte güneşler yoldayken iplik boşta görünmesin
    if (busy || !FX.rotate) return;
    var th0 = h.theta;
    // Bu açıda kurulmuş ışınları işaretle (dünya konumuyla kurulurlar; sonraki dönüş farkı kadar çevrilir)
    if (highlightLines) for (var q = 0; q < highlightLines.length; q++) {
        if (highlightLines[q].userData.fxT0 === undefined) highlightLines[q].userData.fxT0 = th0;
    }
    var sel = _fxSel(), sx = 0, sy = 0, sz = 0, follow = false;
    if (sel) {
        sx = sel.x; sy = sel.y; sz = sel.z;
        var tg = controls.target, fx = tg.x - sx, fy = tg.y - sy, fz = tg.z - sz;
        follow = fx * fx + fy * fy + fz * fz < FX_TUNE.followDist * FX_TUNE.followDist;
    }
    h.theta = (th0 + dt * (Math.PI * 2 / NUZUL.rotPeriod) * FX.speed) % (Math.PI * 2);
    var c = Math.cos(h.theta), s = Math.sin(h.theta), b = h.base, i, n;
    for (i = 0; i < nodes.length; i++) {
        n = nodes[i];
        n.y = b[i * 2] * c - b[i * 2 + 1] * s;
        n.z = b[i * 2] * s + b[i * 2 + 1] * c;
    }
    if (ayahMesh) ayahMesh.rotation.x = h.theta;
    if (lineSegments) lineSegments.rotation.x = h.theta;
    h.lines.rotation.x = h.theta;
    for (i = 0; i < surahGroups.length; i++) { n = surahGroups[i].userData.nodeData; surahGroups[i].position.set(n.x, n.y, n.z); }
    for (i = 0; i < labelSprites.length && i < ayahNodes.length; i++) {
        n = ayahNodes[i];
        var ls = labelSprites[i];
        ls.position.set(n.x, n.y + 1200, n.z);
        if (ls.sprite) ls.sprite.position.copy(ls.position);
    }
    if (highlightLines) for (i = 0; i < highlightLines.length; i++) {
        var m = highlightLines[i];
        m.rotation.x = h.theta - m.userData.fxT0;
        if (sel && m.material.uniforms && m.material.uniforms.uFocus) m.material.uniforms.uFocus.value.set(sel.x, sel.y, sel.z);
    }
    if (sel) {
        if (selCorona && selCorona.visible) selCorona.position.set(sel.x, sel.y, sel.z);
        // Yakından bakılan yıldız ekranda sabit kalsın: kamera ve hedef yıldızla birlikte ötelenir
        if (follow) {
            var ax = sel.x - sx, ay = sel.y - sy, az = sel.z - sz;
            camera.position.x += ax; camera.position.y += ay; camera.position.z += az;
            controls.target.x += ax; controls.target.y += ay; controls.target.z += az;
        }
    }
};

// ── #5 Kök akışı: seçili ayetten ilişkili ayetlere, neon ışınlar boyunca ──
var _fxFlowBuild = () => {
    _fxDispose(_fx.flow); _fx.flow = null;
    _fx.flowHL = highlightLines;
    if (!highlightLines || !highlightLines.length) return;
    var sel = _fxSel(), beams = [];
    for (var i = 0; i < highlightLines.length && beams.length < FX_TUNE.flowMaxBeams; i++) {
        var m = highlightLines[i], p = m.userData.pair;
        if (!p) continue;   // dış parıltı tüpü
        var a = _fx.idx.get(p.n1), b = _fx.idx.get(p.n2);
        if (!a || !b || a === b) continue;
        if (sel && b === sel) { var t = a; a = b; b = t; }   // yön: seçili ayetten dışarı
        beams.push({ a: a, b: b, color: m.material.uniforms.uColor.value, off: (beams.length * 0.381966) % 1 });
    }
    if (!beams.length) return;
    var pts = _fxPoints(beams.length * FX_TUNE.flowPerBeam, FX_TUNE.flowSize);
    pts.userData.beams = beams;
    scene.add(pts);
    _fx.flow = pts;
};
var _fxFlowStep = (dt, busy) => {
    if (highlightLines !== _fx.flowHL) _fxFlowBuild();
    var pts = _fx.flow;
    if (!pts) return;
    pts.visible = FX.flow && perfMode !== 'low' && !busy;
    if (!pts.visible) return;
    _fx.flowPhase = (_fx.flowPhase + dt * FX_TUNE.flowRate * FX.speed) % 1;
    var beams = pts.userData.beams, K = FX_TUNE.flowPerBeam;
    var pa = pts.geometry.attributes.position.array, ca = pts.geometry.attributes.color.array, o = 0;
    for (var i = 0; i < beams.length; i++) {
        var bm = beams[i], a = bm.a, b = bm.b, col = bm.color;
        var dx = b.x - a.x, dy = b.y - a.y, dz = b.z - a.z;
        var L = Math.sqrt(dx * dx + dy * dy + dz * dz) || 1;
        // Üstel yol: parçacık kaynağın yüzeyinden çıkar, uzaklaştıkça hızlanır. Işın birkaç bin birim de
        // olsa on milyonlarca birim de olsa her yakınlıkta akış görünür.
        var d0 = Math.min((String(a.id).split(':')[1] === '1' ? 1500 : 400) * 1.6, L * 0.5), ratio = L / d0;
        for (var k = 0; k < K; k++, o += 3) {
            var p = (_fx.flowPhase + bm.off + k / K) % 1;
            var f = d0 * Math.pow(ratio, p) / L;
            pa[o] = a.x + dx * f; pa[o + 1] = a.y + dy * f; pa[o + 2] = a.z + dz * f;
            var fade = _fxSmooth(p / 0.1) * _fxSmooth((1 - p) / 0.15);
            ca[o] = (col.r * 0.65 + 0.35) * fade; ca[o + 1] = (col.g * 0.65 + 0.35) * fade; ca[o + 2] = (col.b * 0.65 + 0.35) * fade;
        }
    }
    pts.geometry.attributes.position.needsUpdate = true;
    pts.geometry.attributes.color.needsUpdate = true;
};

// ── #6 Kök takımyıldızı: seçili kökü taşıyan ayetler, seçili ayetten dışa doğru adım adım birleşir ──
// HUD'da bir kök rozetine tıklanınca o kökün takımyıldızı çizilir (tooltip.js toggleHudRootDetail)
var fxPickRoot = (root) => { _fx.pickRoot = root; _fx.conSel = null; };
window.fxPickRoot = fxPickRoot;
var _fxConBuild = (sel) => {
    _fxDispose(_fx.con); _fx.con = null;
    if (!sel) return;
    var root = _fx.pickRoot;
    if (!root || !rootMap.has(root)) {
        // Varsayılan: ayetin en seyrek (en ayırt edici) kökü — kalabalık kökler gökyüzünü doldurur
        var best = Infinity;
        (sel.roots || []).forEach(function (r) {
            var ids = rootMap.get(r);
            if (ids && ids.length >= 2 && ids.length < best) { best = ids.length; root = r; }
        });
        if (best === Infinity) return;
    }
    _fx.conRoot = root;
    var raw = rootMap.get(root), ids = [];
    for (var i = 0; i < raw.length; i++) if (!ids.length || ids[ids.length - 1] !== raw[i]) ids.push(raw[i]);
    if (ids.length < 2) return;
    var pos = Math.max(0, ids.indexOf(nodes.indexOf(sel)));
    if (ids.length > FX_TUNE.constelMax) {
        var st = Math.max(0, Math.min(ids.length - FX_TUNE.constelMax, pos - (FX_TUNE.constelMax >> 1)));
        ids = ids.slice(st, st + FX_TUNE.constelMax); pos -= st;
    }
    // Çiziliş sırası: seçili ayetten iki yana, Mushaf sırasındaki komşudan komşuya
    var seq = [nodes[ids[pos]]], segs = [];
    for (var d = 1; d < ids.length; d++) {
        if (pos + d < ids.length) { seq.push(nodes[ids[pos + d]]); segs.push([nodes[ids[pos + d - 1]], nodes[ids[pos + d]]]); }
        if (pos - d >= 0) { seq.push(nodes[ids[pos - d]]); segs.push([nodes[ids[pos - d + 1]], nodes[ids[pos - d]]]); }
    }
    var col = _fxRootColor(root);
    var grp = new THREE.Group();
    var line = _fxLines(segs.length * 2, FX_TUNE.constelLine);
    var lc = line.geometry.attributes.color.array;
    for (var j = 0; j < lc.length; j += 3) { lc[j] = col.r; lc[j + 1] = col.g; lc[j + 2] = col.b; }
    var stars = _fxPoints(seq.length, FX_TUNE.constelSize);
    line.geometry.setDrawRange(0, 0); stars.geometry.setDrawRange(0, 1);
    grp.add(line); grp.add(stars);
    grp.userData = { seq: seq, segs: segs, line: line, stars: stars, prog: 0, col: col };
    scene.add(grp);
    _fx.con = grp;
    _fxConPlace(grp);
};
var _fxConPlace = (grp) => {
    var u = grp.userData, lp = u.line.geometry.attributes.position.array, sp = u.stars.geometry.attributes.position.array, i, o;
    for (i = 0, o = 0; i < u.segs.length; i++, o += 6) {
        var a = u.segs[i][0], b = u.segs[i][1];
        lp[o] = a.x; lp[o + 1] = a.y; lp[o + 2] = a.z; lp[o + 3] = b.x; lp[o + 4] = b.y; lp[o + 5] = b.z;
    }
    for (i = 0, o = 0; i < u.seq.length; i++, o += 3) { sp[o] = u.seq[i].x; sp[o + 1] = u.seq[i].y; sp[o + 2] = u.seq[i].z; }
    u.line.geometry.attributes.position.needsUpdate = true;
    u.stars.geometry.attributes.position.needsUpdate = true;
};
var _fxConStep = (dt, busy, elapsed) => {
    var selId = currentHudNode ? currentHudNode.id : null;
    if (!FX.constel) { if (_fx.con) { _fxDispose(_fx.con); _fx.con = null; } _fx.conSel = null; return; }
    if (selId !== _fx.conSel) {
        if (_fx.conSel !== null && selId !== null && _fx.conSel !== selId) _fx.pickRoot = null;   // yeni ayet: kendi köküne dön
        _fx.conSel = selId;
        _fxConBuild(_fxSel());
    }
    var grp = _fx.con;
    if (!grp) return;
    grp.visible = !busy;
    if (busy) return;
    var u = grp.userData;
    if (_fx.helix && FX.rotate) _fxConPlace(grp);   // sarmal dönerken yıldızlarla birlikte taşınır
    if (u.prog < u.segs.length) {
        u.prog = Math.min(u.segs.length, u.prog + dt * FX_TUNE.constelRate * FX.speed);
        var shown = Math.floor(u.prog);
        u.line.geometry.setDrawRange(0, shown * 2);
        u.stars.geometry.setDrawRange(0, shown + 1);
    }
    // Hafif göz kırpma
    var ca = u.stars.geometry.attributes.color.array, nShown = Math.floor(u.prog) + 1, c = u.col;
    for (var i = 0, o = 0; i < nShown && i < u.seq.length; i++, o += 3) {
        var ph = (i * 0.618034) % 1;
        var tw = 0.6 + 0.4 * Math.sin(elapsed * (1.2 + ph * 1.6) + ph * 40);
        ca[o] = (c.r * 0.6 + 0.4) * tw; ca[o + 1] = (c.g * 0.6 + 0.4) * tw; ca[o + 2] = (c.b * 0.6 + 0.4) * tw;
    }
    u.stars.geometry.attributes.color.needsUpdate = true;
};

// ── #17 İmleç ağı: imlecin altındaki ayetle ortak kökü olan yakın ayetler (ekran uzayı) ──
window.addEventListener('mousemove', function (e) {
    _fx.mx = e.clientX; _fx.my = e.clientY;
    _fx.mOn = !!renderer && e.target === renderer.domElement;
});
document.addEventListener('mouseleave', function () { _fx.mOn = false; });
var _fxCurM = new THREE.Matrix4();
var _fxCursorCompute = () => {
    var T = FX_TUNE, ln = _fx.cur, rect = renderer.domElement.getBoundingClientRect();
    var w = rect.width, h = rect.height, px = _fx.mx - rect.left, py = _fx.my - rect.top;
    var e = _fxCurM.multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse).elements;
    var R2 = T.cursorRadius * T.cursorRadius, cand = [], anchor = null, aD = T.cursorAnchorPx * T.cursorAnchorPx;
    for (var i = 0; i < nodes.length; i++) {
        var n = nodes[i], x = n.x, y = n.y, z = n.z;
        var cw = e[3] * x + e[7] * y + e[11] * z + e[15];
        if (cw <= 0) continue;   // kameranın arkasında
        var dx = ((e[0] * x + e[4] * y + e[8] * z + e[12]) / cw * 0.5 + 0.5) * w - px;
        if (dx > T.cursorRadius || dx < -T.cursorRadius) continue;
        var dy = (0.5 - (e[1] * x + e[5] * y + e[9] * z + e[13]) / cw * 0.5) * h - py;
        var d2 = dx * dx + dy * dy;
        if (d2 > R2) continue;
        if (d2 < aD) { aD = d2; anchor = n; }
        cand.push(n, d2);
    }
    var count = 0;
    if (anchor && anchor.roots && anchor.roots.length) {
        var pa = ln.geometry.attributes.position.array, ca = ln.geometry.attributes.color.array, links = [];
        for (var j = 0; j < cand.length; j += 2) {
            var c = cand[j];
            if (c === anchor || !c.roots) continue;
            for (var r = 0; r < c.roots.length; r++) {
                if (anchor.roots.indexOf(c.roots[r]) >= 0) { links.push({ n: c, d2: cand[j + 1], root: c.roots[r] }); break; }
            }
        }
        if (links.length > T.cursorMax) { links.sort(function (p, q) { return p.d2 - q.d2; }); links.length = T.cursorMax; }
        for (var k = 0, o = 0; k < links.length; k++, o += 6) {
            var lk = links[k], col = _fxRootColor(lk.root), f = 1 - Math.sqrt(lk.d2) / T.cursorRadius;   // uzaklaştıkça söner
            pa[o] = anchor.x; pa[o + 1] = anchor.y; pa[o + 2] = anchor.z;
            pa[o + 3] = lk.n.x; pa[o + 4] = lk.n.y; pa[o + 5] = lk.n.z;
            ca[o] = col.r; ca[o + 1] = col.g; ca[o + 2] = col.b;
            ca[o + 3] = col.r * f; ca[o + 4] = col.g * f; ca[o + 5] = col.b * f;
        }
        count = links.length;
        ln.geometry.attributes.position.needsUpdate = true;
        ln.geometry.attributes.color.needsUpdate = true;
    }
    if (count) ln.geometry.setDrawRange(0, count * 2);   // bağ yoksa eski çizgiler yerinde söner
    return count;
};
var _fxCursorStep = (dt, busy) => {
    var on = FX.cursor && perfMode !== 'low' && !busy && _fx.mOn && nodes.length > 0;
    if (!on && !_fx.cur) return;
    if (!_fx.cur) {
        _fx.cur = _fxLines(FX_TUNE.cursorMax * 2, 0);
        _fx.cur.geometry.setDrawRange(0, 0);
        _fx.cur.renderOrder = 5;
        scene.add(_fx.cur);
    }
    if (on) {
        _fx.curAcc += dt;
        if (_fx.curAcc >= FX_TUNE.cursorEvery) {
            _fx.curAcc = 0;
            // İmleç de kamera da kıpırdamadıysa (ve sarmal dönmüyorsa) yeniden hesaplama
            var cp = camera.position, cq = camera.quaternion, k = _fx.curKey;
            var moved = k[0] !== _fx.mx || k[1] !== _fx.my || k[2] !== cp.x || k[3] !== cp.y || k[4] !== cp.z ||
                k[5] !== cq.x || k[6] !== cq.y || k[7] !== cq.z || k[8] !== cq.w || k[9] !== camera.fov || (_fx.helix && FX.rotate);
            if (moved) {
                _fx.curKey = [_fx.mx, _fx.my, cp.x, cp.y, cp.z, cq.x, cq.y, cq.z, cq.w, camera.fov];
                _fx.curHas = _fxCursorCompute() > 0;
            }
        }
    } else {
        _fx.curHas = false; _fx.curKey = [];
    }
    var target = on && _fx.curHas ? 0.8 : 0;
    _fx.curA += (target - _fx.curA) * Math.min(1, dt * 7);
    if (_fx.curA < 0.01 && target === 0) _fx.curA = 0;
    _fx.cur.material.opacity = _fx.curA;
    _fx.cur.visible = _fx.curA > 0 && !busy;
};

// ── Her karede (warp.js animate) ─────────────────────────────
var fxUpdate = (dt, elapsed) => {
    if (!scene || !camera || !controls) return;
    if (nodes !== _fx.nodes) _fxOnData();
    var busy = warpActive || !!layoutMorph;   // ışık hızında ve yerleşim geçişinde efektler gizli
    _fxHelixStep(dt, busy);                   // önce dönüş: diğerleri güncel konumları okur
    _fxFlowStep(dt, busy);
    _fxConStep(dt, busy, elapsed);
    _fxCursorStep(dt, busy);
};
