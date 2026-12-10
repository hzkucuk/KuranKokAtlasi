var fetchDataAutomatically = async () => {
    try {
        // SQLite API'den yukle (desktop mod)
        var [dataRes, rootsRes] = await Promise.all([
            fetch('/api/db/data').catch(() => null),
            fetch('/api/db/roots-dict').catch(() => null)
        ]);
        if (dataRes && dataRes.ok) {
            var data = await dataRes.json();
            originalData = data;
            processData(data);
        }
        if (rootsRes && rootsRes.ok) {
            rootDictionary = await rootsRes.json();
        }
        // API basarisiz — web modda sql.js ile DB'den oku
        if (!dataRes || !dataRes.ok) {
            var db = await WebDB.init();
            if (db) {
                var data = WebDB.getFullData();
                originalData = data;
                processData(data);
                rootDictionary = WebDB.getFullRoots();
            }
        }
    } catch (e) {
        console.log("Veri yuklenemedi:", e);
    } finally {
        hideLoadingScreen();
    }
};

var createTextSprite = (text, isSurah) => {
    var canvas = document.createElement('canvas');
    var ctx = canvas.getContext('2d');
    canvas.width = 512; canvas.height = 64;
    ctx.font = `bold ${isSurah ? 40 : 30}px Inter, sans-serif`;
    ctx.fillStyle = isSurah ? '#00f2ff' : '#ffffff';
    ctx.textAlign = 'center'; ctx.textBaseline = 'middle';
    ctx.fillText(text, canvas.width / 2, canvas.height / 2);
    var texture = new THREE.CanvasTexture(canvas);
    var mat = new THREE.SpriteMaterial({ map: texture, transparent: true, depthTest: false });
    var sprite = new THREE.Sprite(mat);
    var s = isSurah ? 5000 : 3000;
    sprite.scale.set(s, s * (canvas.height / canvas.width), 1);
    return sprite;
};

// Ayet etiketleri: tembel olusturma + en fazla _LABEL_POOL_MAX sprite (LRU)
var _LABEL_POOL_MAX = 300;
var _labelPool = [];
var _releaseLabelSprite = (slot) => {
    if (!slot.sprite) return;
    scene.remove(slot.sprite);
    if (slot.sprite.material) {
        if (slot.sprite.material.map) slot.sprite.material.map.dispose();
        slot.sprite.material.dispose();
    }
    slot.sprite = null;
};
var syncVerseLabels = (frame) => {
    for (var i = 0; i < labelSprites.length; i++) {
        var s = labelSprites[i];
        if (s.visible) {
            if (!s.sprite) {
                s.sprite = createTextSprite(s.text, false);
                s.sprite.position.copy(s.position);
                scene.add(s.sprite);
                _labelPool.push(s);
            }
            s.sprite.visible = true;
            s.lastUsed = frame;
        } else if (s.sprite) {
            s.sprite.visible = false;
        }
    }
    if (_labelPool.length > _LABEL_POOL_MAX) {
        _labelPool.sort((a, b) => a.lastUsed - b.lastUsed);
        var drop = _labelPool.length - _LABEL_POOL_MAX, kept = [];
        for (var j = 0; j < _labelPool.length; j++) {
            var p = _labelPool[j];
            if (drop > 0 && !p.visible) { _releaseLabelSprite(p); drop--; }
            else kept.push(p);
        }
        _labelPool = kept;
    }
};

// Dünya-Ay ölçeği: Dünya r=6371km, Ay r=1737km (0.27×), mesafe=384400km (60×Dünya r)
// Sure (Dünya) = 1500, Ayet (Ay) = 400, yörünge mesafesi = 45000 (30×sure r)
var calcLayoutPositions = (surahIds, layoutType) => {
    var _rng = makeLayoutRng('surah:' + layoutType);
    var surahPosMap = {};
    var ayahScatterR, scatterThickness;

    switch(layoutType) {
        case 'spiral': {
            // Sarmal Gökada: Fâtiha merkezde, kalan 113 sure Mushaf sırasıyla 4 kola
            // ardışık bloklar halinde dizilir (1. kol 2–30, 2. kol 31–59 ...). Kollar dışa doğru kıvrılır.
            ayahScatterR = 0; scatterThickness = 0;
            var rest = surahIds.slice(1);
            var per = Math.ceil(rest.length / SPIRAL.arms);
            surahPosMap[surahIds[0]] = { x: 0, y: 0, z: 0 };
            rest.forEach((sid, i) => {
                var arm = Math.floor(i / per), k = i % per;
                var cnt = Math.min(per, rest.length - arm * per);
                var t = cnt > 1 ? k / (cnt - 1) : 0;
                var p = spiralArmPoint(arm, t);
                surahPosMap[sid] = { x: p.x, y: 0, z: p.z };
            });
            break;
        }
        case 'galaxy': {
            var totalTurns = 4;
            var maxRadius = 25000000;
            ayahScatterR = 60000;
            scatterThickness = 300000;
            surahIds.forEach((sid, sIdx) => {
                var t = sIdx / Math.max(surahIds.length - 1, 1);
                var theta = t * totalTurns * Math.PI * 2;
                var r = t * maxRadius;
                surahPosMap[sid] = { x: Math.cos(theta) * r, y: 0, z: Math.sin(theta) * r };
            });
            break;
        }
        case 'nebula': {
            var clusterCount = 7;
            var clusterSpread = 12000000;
            var clusterRadius = 4000000;
            ayahScatterR = 400000;
            scatterThickness = 400000;
            var clusters = [];
            for (var i = 0; i < clusterCount; i++) {
                var phi = Math.acos(1 - 2 * (i + 0.5) / clusterCount);
                var theta = Math.PI * (1 + Math.sqrt(5)) * i;
                clusters.push({
                    x: Math.sin(phi) * Math.cos(theta) * clusterSpread,
                    y: Math.sin(phi) * Math.sin(theta) * clusterSpread * 0.4,
                    z: Math.cos(phi) * clusterSpread
                });
            }
            var gaussRand = () => {
                var u = 0, v = 0;
                while (u === 0) u = _rng();
                while (v === 0) v = _rng();
                return Math.sqrt(-2 * Math.log(u)) * Math.cos(2 * Math.PI * v);
            };
            surahIds.forEach((sid, sIdx) => {
                var ci = sIdx % clusterCount;
                var cc = clusters[ci];
                surahPosMap[sid] = {
                    x: cc.x + gaussRand() * clusterRadius,
                    y: cc.y + gaussRand() * clusterRadius * 0.3,
                    z: cc.z + gaussRand() * clusterRadius
                };
            });
            break;
        }
        case 'cube': {
            var dim = 5;
            var spacing = 5000000;
            ayahScatterR = 300000;
            scatterThickness = 300000;
            var offset = (dim - 1) / 2 * spacing;
            surahIds.forEach((sid, sIdx) => {
                var ix = sIdx % dim;
                var iy = Math.floor(sIdx / dim) % dim;
                var iz = Math.floor(sIdx / (dim * dim));
                surahPosMap[sid] = {
                    x: ix * spacing - offset,
                    y: iy * spacing - offset,
                    z: iz * spacing - offset
                };
            });
            break;
        }
        case 'sphere': {
            var sphereRadius = 20000000;
            ayahScatterR = 350000;
            scatterThickness = 350000;
            var golden = Math.PI * (3 - Math.sqrt(5));
            surahIds.forEach((sid, sIdx) => {
                var yNorm = 1 - (sIdx / Math.max(surahIds.length - 1, 1)) * 2;
                var radH = Math.sqrt(1 - yNorm * yNorm);
                var theta = golden * sIdx;
                surahPosMap[sid] = {
                    x: Math.cos(theta) * radH * sphereRadius,
                    y: yNorm * sphereRadius,
                    z: Math.sin(theta) * radH * sphereRadius
                };
            });
            break;
        }
        case 'allah': {
            var S = 3000000;
            ayahScatterR = 55000;
            scatterThickness = 55000;
            // Hat sanatçısı yaklaşımı:
            // 1) Bezier vuruşları hat çizgilerini tanımlar
            // 2) Sureler bu çizgilerin etrafında 3D helix (sarmal) ile sarılır
            // 3) Ayetler her surenin etrafında mini-spiral ile dolanır (processData'da)
            var cbez = function(p0, p1, p2, p3, n) {
                var pts = [];
                for (var bi = 0; bi <= n; bi++) {
                    var t = bi / n, mt = 1 - t;
                    pts.push([
                        mt*mt*mt*p0[0] + 3*mt*mt*t*p1[0] + 3*mt*t*t*p2[0] + t*t*t*p3[0],
                        mt*mt*mt*p0[1] + 3*mt*mt*t*p1[1] + 3*mt*t*t*p2[1] + t*t*t*p3[1]
                    ]);
                }
                return pts;
            };
            var strokeDefs = [
                { pts: cbez([6.5, -0.15], [5.8, -0.1], [5.5, 2.5], [5, 6], 20), count: 10 },
                { pts: cbez([3.5, -0.35], [2.8, -0.15], [2.5, 4], [2.1, 11], 24), count: 16 },
                { pts: cbez([1.3, -0.25], [0.6, -0.1], [0.3, 4], [-0.2, 11], 24), count: 16 },
                { pts: cbez([7, -0.1], [3.5, -0.6], [0.5, -0.5], [-2.5, -0.2], 22), count: 18 },
                { pts: cbez([-2.5, -0.2], [-4, -4], [-7.5, -7], [-10, -4.5], 30), count: 26 },
                { pts: cbez([-10, -4.5], [-10.5, -2], [-8.5, 0], [-7, -0.8], 22), count: 18 },
                { pts: cbez([0.5, 12], [1, 12.8], [1.8, 12.8], [2.2, 12], 12), count: 10 }
            ];
            var helixR = 0.25;
            var sIdx2 = 0;
            strokeDefs.forEach(function(def) {
                var pts = def.pts;
                var count = Math.min(def.count, surahIds.length - sIdx2);
                var totalTurns = Math.max(2, count / 4);
                for (var pi = 0; pi < count; pi++) {
                    var t = count > 1 ? pi / (count - 1) : 0;
                    var fi = t * (pts.length - 1);
                    var lo = Math.floor(fi);
                    var hi = Math.min(lo + 1, pts.length - 1);
                    var fr = fi - lo;
                    var cx = pts[lo][0] + (pts[hi][0] - pts[lo][0]) * fr;
                    var cy = pts[lo][1] + (pts[hi][1] - pts[lo][1]) * fr;
                    var pI = Math.max(0, lo - 1);
                    var nI = Math.min(pts.length - 1, hi + 1);
                    var tx = pts[nI][0] - pts[pI][0];
                    var ty = pts[nI][1] - pts[pI][1];
                    var tL = Math.sqrt(tx * tx + ty * ty) || 1;
                    tx /= tL; ty /= tL;
                    var nx = -ty, ny = tx;
                    var theta = t * totalTurns * Math.PI * 2;
                    surahPosMap[surahIds[sIdx2]] = {
                        x: (cx + helixR * Math.cos(theta) * nx) * S,
                        y: (cy + helixR * Math.cos(theta) * ny) * S,
                        z: helixR * Math.sin(theta) * S
                    };
                    sIdx2++;
                }
            });
            break;
        }
    }
    return { surahPosMap, ayahScatterR, scatterThickness };
};

var toggleLayoutMenu = () => {
    var menu = document.getElementById('layout-menu');
    menu.classList.toggle('hidden');
    var close = (e) => {
        if (!document.getElementById('layout-menu-wrap').contains(e.target)) {
            menu.classList.add('hidden');
            document.removeEventListener('click', close);
        }
    };
    if (!menu.classList.contains('hidden')) setTimeout(() => document.addEventListener('click', close), 0);
};

var switchLayout = (type) => {
    currentLayout = type;
    document.querySelectorAll('.layout-option[data-layout]').forEach(btn => {
        btn.classList.toggle('active', btn.dataset.layout === type);
    });
    document.getElementById('layout-menu').classList.add('hidden');
    // Akıcı geçiş: eski konumlar saklanır, yeni sahne kurulunca yıldızlar eski yerlerinden yenisine akar
    var oldPos = new Map();
    nodes.forEach(n => { if (n.x !== undefined) oldPos.set(n.id, [n.x, n.y, n.z]); });
    if (originalData) processData(originalData);
    else if (nodes.length > 0) processData({ nodes });
    if (oldPos.size && perfMode !== 'low') startLayoutMorph(oldPos);
};

var _morphDummy = new THREE.Object3D();
var startLayoutMorph = (oldPos) => {
    if (layoutMorph && layoutMorph.pts) { scene.remove(layoutMorph.pts); layoutMorph.pts.geometry.dispose(); layoutMorph.pts.material.dispose(); }
    var ayFrom = new Float32Array(ayahNodes.length * 3), ayTo = new Float32Array(ayahNodes.length * 3);
    ayahNodes.forEach((a, i) => {
        var o = oldPos.get(a.id) || [a.x, a.y, a.z];
        ayFrom.set(o, i * 3); ayTo.set([a.x, a.y, a.z], i * 3);
    });
    var sFrom = surahGroups.map(g => { var n = g.userData.nodeData; return oldPos.get(n.id) || [n.x, n.y, n.z]; });
    var sTo = surahGroups.map(g => [g.position.x, g.position.y, g.position.z]);
    // Akış parçacıkları: uzaktan küreler piksel altında kalır; geçiş boyunca her ayet renkli bir nokta olarak görünür
    var mpos = new Float32Array(ayFrom), mcol = new Float32Array(ayahNodes.length * 3);
    for (var ci = 0; ci < ayahNodes.length; ci++) {
        var cc = new THREE.Color(); ayahMesh.getColorAt(ci, cc);
        mcol[ci * 3] = cc.r * 0.8; mcol[ci * 3 + 1] = cc.g * 0.8; mcol[ci * 3 + 2] = cc.b * 0.8;   // bloom eşiğinin altında
    }
    var mg = new THREE.BufferGeometry();
    mg.setAttribute('position', new THREE.BufferAttribute(mpos, 3));
    mg.setAttribute('color', new THREE.BufferAttribute(mcol, 3));
    var morphPts = new THREE.Points(mg, new THREE.PointsMaterial({
        size: 2, sizeAttenuation: false, vertexColors: true, transparent: true,
        depthWrite: false   // normal karışım: yoğun yerde üst üste binip beyaz buluta dönmesin
    }));
    morphPts.frustumCulled = false;
    morphPts.raycast = function () {};
    scene.add(morphPts);
    layoutMorph = { t: 0, dur: 1.6, ayFrom, ayTo, sFrom, sTo, pts: morphPts };
    if (lineSegments) lineSegments.visible = false;
    if (galaxyParticles) galaxyParticles.material.uniforms.uFade.value = 0;
    stepLayoutMorph(0);
};

// Her karede çağrılır (warp.js animate); bitince çizgiler geri gelir
var stepLayoutMorph = (dt) => {
    var m = layoutMorph;
    if (!m) return;
    m.t += dt;
    var p = Math.min(m.t / m.dur, 1);
    var e = p < 0.5 ? 4 * p * p * p : 1 - Math.pow(-2 * p + 2, 3) / 2;
    var f = m.ayFrom, to = m.ayTo, d = _morphDummy;
    for (var i = 0, n = ayahNodes.length; i < n; i++) {
        var k = i * 3;
        d.position.set(f[k] + (to[k] - f[k]) * e, f[k + 1] + (to[k + 1] - f[k + 1]) * e, f[k + 2] + (to[k + 2] - f[k + 2]) * e);
        d.updateMatrix();
        ayahMesh.setMatrixAt(i, d.matrix);
        if (m.pts) { var pa = m.pts.geometry.attributes.position.array; pa[k] = d.position.x; pa[k + 1] = d.position.y; pa[k + 2] = d.position.z; }
    }
    ayahMesh.instanceMatrix.needsUpdate = true;
    if (m.pts) {
        m.pts.geometry.attributes.position.needsUpdate = true;
        // Sonda yumuşakça söner, kök çizgileri geri gelir
        m.pts.material.opacity = p < 0.8 ? 1 : 1 - (p - 0.8) / 0.2;
    }
    surahGroups.forEach((g, i) => {
        var a = m.sFrom[i], b = m.sTo[i];
        g.position.set(a[0] + (b[0] - a[0]) * e, a[1] + (b[1] - a[1]) * e, a[2] + (b[2] - a[2]) * e);
    });
    if (galaxyParticles) galaxyParticles.material.uniforms.uFade.value = e;
    if (p >= 1) {
        if (lineSegments) lineSegments.visible = true;
        if (m.pts) { scene.remove(m.pts); m.pts.geometry.dispose(); m.pts.material.dispose(); }
        layoutMorph = null;
    }
};

var getLayoutLabel = (type) => { var icons = { spiral: '🌀', galaxy: '🌌', nebula: '🌫️', cube: '📦', sphere: '🔮', allah: '🕋' }; return (icons[type] || '') + ' ' + (type === 'allah' ? 'الله' : t('layout.' + type)); };

var updateStatsPanel = () => {
    var p = document.getElementById('stats-panel');
    if (!p) return;
    var s = sceneStats;
    var layoutName = getLayoutLabel(s.layout);
    p.querySelector('#stat-layout').textContent = layoutName;
    p.querySelector('#stat-surahs').textContent = s.surahCount.toLocaleString('tr-TR');
    p.querySelector('#stat-ayahs').textContent = s.ayahCount.toLocaleString('tr-TR');
    p.querySelector('#stat-nodes').textContent = s.totalNodes.toLocaleString('tr-TR');
    p.querySelector('#stat-roots').textContent = s.uniqueRoots.toLocaleString('tr-TR');
    p.querySelector('#stat-connected').textContent = s.connectedRoots.toLocaleString('tr-TR');
    p.querySelector('#stat-lines').textContent = s.lineSegmentCount.toLocaleString('tr-TR');
};

var toggleStats = () => {
    var p = document.getElementById('stats-panel');
    if (p) p.classList.toggle('hidden');
};

var processData = (data) => {
    if (!data || !data.nodes) return;
    surahGroups.forEach(g => { scene.remove(g); g.traverse(child => { if (child.isMesh) { child.geometry?.dispose(); if (child.material) { if (Array.isArray(child.material)) child.material.forEach(m => m.dispose()); else child.material.dispose(); } } if (child.isSprite) { child.material?.map?.dispose(); child.material?.dispose(); } }); });
    if(ayahMesh) { scene.remove(ayahMesh); ayahMesh.geometry?.dispose(); ayahMesh.material?.dispose(); }
    if(lineSegments) { scene.remove(lineSegments); lineSegments.geometry?.dispose(); lineSegments.material?.dispose(); }
     labelSprites.forEach(s => { _releaseLabelSprite(s); });
     _labelPool = [];
     if (highlightLines) { highlightLines.forEach(l => { scene.remove(l); l.geometry?.dispose(); l.material?.dispose(); }); highlightLines = []; }
     surahGroups = []; coronaMeshes = []; ayahNodes = []; rootMap.clear(); labelSprites = []; lineNodePairs = [];
    nodes = data.nodes.map(n => ({ ...n, roots: Array.isArray(n.roots) ? n.roots : [], dipnot: n.dipnot || '' }));
    // Duplike metin düğümlerinde kök hizalamasını düzelt (Uthmani/Diyanet hat farkı)
    var _diac = /[\u064B-\u0650\u0652-\u0670\u065F\u06D6-\u06ED\u0640\u0651]/g;
    var _norm = t => t.replace(_diac, '').replace(/[\u0623\u0625\u0622\u0627\u0621\u0671]/g, '\u0627').replace(/[\u064A\u0649\u0626]/g, '\u064A').replace(/\u0624/g, '\u0648').replace(/\u0629/g, '\u062A').replace(/\s+/g, ' ').trim();
    var _hasUthmani = t => t.includes('\u0671') || t.includes('\u06DF');
    for (var di = 0; di < nodes.length - 1; di++) {
        if (!nodes[di].text || !nodes[di+1].text) continue;
        if (nodes[di].id.split(':')[0] !== nodes[di+1].id.split(':')[0]) continue;
        if (_hasUthmani(nodes[di].text) === _hasUthmani(nodes[di+1].text)) continue;
        var dw1 = _norm(nodes[di].text).split(' '), dw2 = _norm(nodes[di+1].text).split(' ');
        if (dw1.length < 5 || dw2.length < 5) continue;
        var dwm = Math.min(dw1.length, dw2.length), dwc = 0;
        for (var dj = 0; dj < dwm; dj++) { if (dw1[dj] === dw2[dj]) dwc++; }
        if (dwc / dwm > 0.7) nodes[di+1].roots = [...nodes[di].roots];
    }
    var surahIds = [...new Set(nodes.map(n => n.id.split(':')[0]))].sort((a,b) => parseInt(a)-parseInt(b));

    // Surah başına ayet sayısı
    var surahAyahCounts = {};
    surahIds.forEach(sid => {
        surahAyahCounts[sid] = nodes.filter(n => n.id.split(':')[0] === sid).length;
    });

    // Yerleşim modeline göre pozisyon hesapla
    var layout = calcLayoutPositions(surahIds, currentLayout);
    var surahPosMap = layout.surahPosMap;
    var ayahScatterR = layout.ayahScatterR;
    var scatterThickness = layout.scatterThickness;

    var _rng = makeLayoutRng('ayah:' + currentLayout);
    var lineV = []; var lineC = [];

    nodes.forEach((node, idx) => {
        var parts = node.id.split(':');
        var surahNum = parts[0];
        var ayahNum = parseInt(parts[1]);
        var sp = surahPosMap[surahNum];

        if (ayahNum === 1) {
            node.x = sp.x; node.y = sp.y; node.z = sp.z;
            var g = new THREE.Group();
            g.position.set(node.x, node.y, node.z);
            g.userData = { nodeData: node };
            var c = surahNum === '1' ? new THREE.Color(0xff0000) : new THREE.Color(getRootCSSColor(surahNum));

            // İç çekirdek küre (güneş gövdesi shader)
            var flagVal = surahNum === '1' ? 0 : _getLangFlagType();
            var coreMat = new THREE.ShaderMaterial({
                uniforms: { time: { value: 0.0 }, uColor: { value: c.clone() }, uFlagType: { value: flagVal } },
                vertexShader: sunBodyVS,
                fragmentShader: sunBodyFS
            });
            var core = new THREE.Mesh(new THREE.SphereGeometry(1500, 64, 64), coreMat);
            core.renderOrder = 2;
            g.add(core);

            // Korona: dışa akan plazma + çıkıntılar (düşük modda gizli, fareyle seçilmez)
            var coronaMat = new THREE.ShaderMaterial({
                uniforms: { time: { value: 0.0 }, uColor: { value: c.clone() }, uSeed: { value: parseInt(surahNum) * 7.31 }, uRadius: { value: 1500 } },
                vertexShader: coronaVS,
                fragmentShader: coronaFS,
                transparent: true,
                blending: THREE.AdditiveBlending,
                depthWrite: false
            });
            var corona = new THREE.Mesh(new THREE.PlaneGeometry(CORONA_EXTENT * 2, CORONA_EXTENT * 2), coronaMat);
            corona.geometry.boundingSphere = new THREE.Sphere(new THREE.Vector3(), 1500 * CORONA_EXTENT * 1.5);
            corona.frustumCulled = false;
            corona.raycast = function () {};
            corona.renderOrder = 3;
            corona.visible = perfMode !== 'low';
            coronaMeshes.push(corona);
            g.add(corona);

            var sLabel = createTextSprite(`${surahNamesTR[surahNum]} ${surahNum}:1`, true);
            sLabel.position.set(0, 4000, 0);
            g.add(sLabel);
            surahGroups.push(g); scene.add(g);
        } else {
            // Ayetler: surenin etrafında dağılım (Dünya-Ay oranı)
            var totalAyahs = surahAyahCounts[surahNum];
            if (currentLayout === 'allah') {
                // Mini-spiral: ayetler sure etrafında sarmal şeklinde dolanır
                var ayahIdx = ayahNum - 2;
                var miniTurns = Math.max(1.5, totalAyahs / 8);
                var miniT = totalAyahs > 2 ? ayahIdx / (totalAyahs - 2) : 0;
                var miniTheta = miniT * miniTurns * Math.PI * 2;
                var miniR = ayahScatterR * (0.3 + 0.7 * miniT);
                var miniH = (miniT - 0.5) * scatterThickness * 2;
                node.x = sp.x + Math.cos(miniTheta) * miniR;
                node.y = sp.y + miniH;
                node.z = sp.z + Math.sin(miniTheta) * miniR;
            } else if (currentLayout === 'spiral') {
                // Ayçiçeği düzeni: ayetler sıra numarasıyla, sure güneşinin çevresinde düz bir diske
                // altın açıyla dizilir; 2. ayet merkeze en yakın, son ayet en dışta.
                var j = ayahNum - 1;
                var rr = SPIRAL.ayahStep * Math.sqrt(j + 1.5);
                var th = j * 2.399963229728653 + parseInt(surahNum) * 0.7;
                node.x = sp.x + Math.cos(th) * rr;
                node.y = sp.y;
                node.z = sp.z + Math.sin(th) * rr;
            } else if (currentLayout === 'galaxy') {
                var angle = _rng() * Math.PI * 2;
                var dist = (_rng() * 0.7 + 0.3) * ayahScatterR;
                var isUpper = ayahNum <= Math.ceil(totalAyahs / 2);
                node.x = sp.x + Math.cos(angle) * dist;
                node.z = sp.z + Math.sin(angle) * dist;
                node.y = sp.y + (isUpper ? 1 : -1) * (_rng() * 0.8 + 0.2) * scatterThickness;
            } else {
                var angle2 = _rng() * Math.PI * 2;
                var dist2 = (_rng() * 0.7 + 0.3) * ayahScatterR;
                var phi = Math.acos(2 * _rng() - 1);
                node.x = sp.x + Math.sin(phi) * Math.cos(angle2) * dist2;
                node.y = sp.y + Math.sin(phi) * Math.sin(angle2) * dist2;
                node.z = sp.z + Math.cos(phi) * dist2;
            }
            ayahNodes.push(node);
        }
        (node.roots || []).forEach(r => { if(!rootMap.has(r)) rootMap.set(r, []); rootMap.get(r).push(idx); });
    });

    // Kök bağlantı çizgileri
    rootMap.forEach((ids, root) => {
        if (ids.length < 2) return;
        var color = new THREE.Color(getRootCSSColor(root));
        for (var i = 0; i < ids.length - 1; i++) {
            var n1 = nodes[ids[i]]; var n2 = nodes[ids[i+1]];
            lineV.push(n1.x, n1.y, n1.z, n2.x, n2.y, n2.z);
            lineC.push(color.r, color.g, color.b, color.r, color.g, color.b);
            lineNodePairs.push({ n1: n1.id, n2: n2.id, root: root });
        }
    });
    var lG = new THREE.BufferGeometry();
    lG.setAttribute('position', new THREE.Float32BufferAttribute(lineV, 3));
    lG.setAttribute('color', new THREE.Float32BufferAttribute(lineC, 3));
    var lineOpacity = (currentLayout === 'galaxy' || currentLayout === 'spiral') ? 0.012 : 0.03;
    lineSegments = new THREE.LineSegments(lG, new THREE.LineBasicMaterial({ vertexColors: true, transparent: true, opacity: lineOpacity, blending: THREE.AdditiveBlending, depthWrite: false }));
    lineSegments.renderOrder = 1; scene.add(lineSegments);

    // Ayet küreleri (surah rengine göre renk + GLSL animasyon)
    // Yüksek kalitede yakından köşeli görünmesin diye daha çok dilim; düşük modda hafif geometri
    var ayahGeo = perfMode === 'low' ? new THREE.SphereGeometry(400, 12, 10) : new THREE.SphereGeometry(400, 32, 24);
    var ayahMat = new THREE.ShaderMaterial({
        uniforms: { time: { value: 0.0 }, uFlagType: { value: _getLangFlagType() } },
        vertexShader: ayahSunVS,
        fragmentShader: ayahSunFS
    });
    ayahMesh = new THREE.InstancedMesh(ayahGeo, ayahMat, ayahNodes.length);
    ayahMesh.instanceColor = new THREE.InstancedBufferAttribute(new Float32Array(ayahNodes.length * 3), 3);
    var dum = new THREE.Object3D();
    ayahNodes.forEach((a, i) => {
        dum.position.set(a.x, a.y, a.z);
        dum.updateMatrix();
        ayahMesh.setMatrixAt(i, dum.matrix);
        var sid = a.id.split(':')[0];
        var c = sid === '1' ? new THREE.Color(0xff0000) : new THREE.Color(getRootCSSColor(sid));
        ayahMesh.setColorAt(i, c);
    });
    ayahMesh.instanceColor.needsUpdate = true;
    ayahMesh.frustumCulled = false;   // örnekler 25M birime yayılı; tek küre sınırıyla kırpılmasın
    scene.add(ayahMesh);

    // Sarmal Gökada: kolları dolduran dekoratif parçacıklar (seçilmez, düşük modda gizli)
    if (galaxyParticles) { scene.remove(galaxyParticles); galaxyParticles.geometry.dispose(); galaxyParticles.material.dispose(); galaxyParticles = null; }
    if (currentLayout === 'spiral') {
        galaxyParticles = buildGalaxyParticles();
        galaxyParticles.visible = perfMode !== 'low';
        scene.add(galaxyParticles);
    }

    // Seçili ayetin koronası (tek mesh, seçime taşınır; sure güneşlerininkiyle aynı shader)
    if (selCorona) scene.remove(selCorona);
    selCorona = new THREE.Mesh(
        new THREE.PlaneGeometry(CORONA_EXTENT * 2, CORONA_EXTENT * 2),
        new THREE.ShaderMaterial({
            uniforms: { time: { value: 0.0 }, uColor: { value: new THREE.Color(0xffffff) }, uSeed: { value: 0.0 }, uRadius: { value: 400 } },
            vertexShader: coronaVS,
            fragmentShader: coronaFS,
            transparent: true,
            blending: THREE.AdditiveBlending,
            depthWrite: false
        })
    );
    selCorona.frustumCulled = false;
    selCorona.raycast = function () {};
    selCorona.renderOrder = 3;
    selCorona.visible = false;
    scene.add(selCorona);
    ayahNodes.forEach(a => {
        var ap = a.id.split(':');
        // Hafif etiket yuvasi: sprite/doku yalnizca gorunur olunca olusturulur (bkz. syncVerseLabels)
        labelSprites.push({
            position: new THREE.Vector3(a.x, a.y + 1200, a.z),
            text: `${surahNamesTR[ap[0]]} ${ap[0]}:${ap[1]}`,
            visible: false, sprite: null, lastUsed: 0
        });
    });

    // İstatistik verilerini güncelle
    var connectedRoots = 0;
    rootMap.forEach(function(ids) { if (ids.length >= 2) connectedRoots++; });
    sceneStats.surahCount = surahIds.length;
    sceneStats.ayahCount = nodes.length;
    sceneStats.totalNodes = surahGroups.length + ayahNodes.length + nebulaMeshes.length + cosmicDustLanes.length + (spaceDust ? 1 : 0);
    sceneStats.uniqueRoots = rootMap.size;
    sceneStats.connectedRoots = connectedRoots;
    sceneStats.lineSegmentCount = lineNodePairs.length;
    sceneStats.layout = currentLayout;
    updateStatsPanel();

    setTimeout(() => {
        if(nodes.length > 0) {
            var lastId = null;
            try { lastId = localStorage.getItem('sgx_last_node'); } catch(e) {}
            var target = lastId ? nodes.find(n => n.id === lastId) : null;
            warpTo(target || nodes[0], true);   // açılış/yerleşim: parlamasız uçuş
        }
    }, 100);
};

// Dil → bayrak tipi eşleme (shader uFlagType: 0=TR, 1=EN, 2=RU, 3=IT, 4=ES)
var _langFlagMap = { 'TR-tr': 0, 'EN-en': 1, 'RU-ru': 2, 'IT-it': 3, 'ES-es': 4 };
var _getLangFlagType = () => {
    var lang = typeof I18n !== 'undefined' ? I18n.getLanguage() : 'TR-tr';
    return _langFlagMap[lang] || 0;
};

// Dil değişince tüm shader'ların bayrak uniform'unu güncelle (Fatiha hariç)
document.addEventListener('languageChanged', function () {
    var ft = _getLangFlagType();
    // Ayet mesh uniform
    if (ayahMesh && ayahMesh.material && ayahMesh.material.uniforms && ayahMesh.material.uniforms.uFlagType) {
        ayahMesh.material.uniforms.uFlagType.value = ft;
    }
    // Sure merkez güneşleri (Fatiha = surah 1 hariç)
    surahGroups.forEach(function (g, i) {
        var isFatiha = g.userData && g.userData.nodeData && g.userData.nodeData.id && g.userData.nodeData.id.startsWith('1:');
        g.traverse(function (child) {
            if (child.isMesh && child.material && child.material.uniforms && child.material.uniforms.uFlagType) {
                child.material.uniforms.uFlagType.value = isFatiha ? 0 : ft;
            }
        });
    });
});

// Seçilen ayetin çevresine korona yerleştir (sure başları kendi koronasını taşır)
var placeSelCorona = (n) => {
    if (!selCorona) return;
    var parts = n && n.id ? n.id.split(':') : null;
    var isAyah = !!parts && parts[1] !== '1';
    selCorona.visible = isAyah && perfMode !== 'low';
    if (!isAyah) return;
    selCorona.position.set(n.x, n.y, n.z);
    selCorona.material.uniforms.uColor.value.set(parts[0] === '1' ? 0xff0000 : getRootCSSColor(parts[0]));
    selCorona.material.uniforms.uSeed.value = (parseInt(parts[0]) * 13 + parseInt(parts[1])) * 0.731;
};

// --- Sarmal Gökada ---
var SPIRAL = { arms: 4, minR: 1800000, maxR: 22000000, spin: 1.25 * Math.PI, ayahStep: 14000 };

// Kol üzerinde t∈[0,1] noktası (sure yerleşimi ve parçacıklar aynı eğriyi kullanır)
var spiralArmPoint = (arm, t) => {
    var r = SPIRAL.minR + t * (SPIRAL.maxR - SPIRAL.minR);
    var th = arm / SPIRAL.arms * Math.PI * 2 + t * SPIRAL.spin;
    return { x: Math.cos(th) * r, z: Math.sin(th) * r, r: r };
};

var galaxyParticleVS = `
    uniform float uTime;
    attribute vec3 aColor;
    attribute float aSeed;
    varying vec3 vColor;
    varying float vAlpha;
    #include <common>
    #include <logdepthbuf_pars_vertex>
    void main() {
        vec4 mv = modelViewMatrix * vec4(position, 1.0);
        gl_PointSize = clamp(4.5e7 * (0.4 + aSeed * 0.8) / max(-mv.z, 1.0), 1.0, 5.0);
        vColor = aColor;
        vAlpha = 0.85 + 0.15 * sin(uTime * 0.5 + aSeed * 40.0);
        gl_Position = projectionMatrix * mv;
        #include <logdepthbuf_vertex>
    }
`;
var galaxyParticleFS = `
    uniform float uFade;
    varying vec3 vColor;
    varying float vAlpha;
    #include <logdepthbuf_pars_fragment>
    void main() {
        #include <logdepthbuf_fragment>
        float d = length(gl_PointCoord - 0.5);
        float a = smoothstep(0.5, 0.0, d) * vAlpha * uFade;
        gl_FragColor = vec4(vColor * a, a);
    }
`;

var buildGalaxyParticles = () => {
    var N = 40000;
    var rng = makeLayoutRng('spiral-particles');
    var pos = new Float32Array(N * 3), col = new Float32Array(N * 3), seed = new Float32Array(N);
    var inner = new THREE.Color(0xffb070), outer = new THREE.Color(0x4a6bff), c = new THREE.Color();
    for (var i = 0; i < N; i++) {
        var arm = i % SPIRAL.arms;
        var t = Math.pow(rng(), 1.3);
        var p = spiralArmPoint(arm, t);
        var spread = 0.06 * p.r + 250000;
        var rx = Math.pow(rng(), 3) * (rng() < 0.5 ? -1 : 1) * spread;
        var ry = Math.pow(rng(), 3) * (rng() < 0.5 ? -1 : 1) * spread * 0.2;
        var rz = Math.pow(rng(), 3) * (rng() < 0.5 ? -1 : 1) * spread;
        pos[i * 3] = p.x + rx; pos[i * 3 + 1] = ry; pos[i * 3 + 2] = p.z + rz;
        c.copy(inner).lerp(outer, t);
        col[i * 3] = c.r; col[i * 3 + 1] = c.g; col[i * 3 + 2] = c.b;
        seed[i] = rng();
    }
    var g = new THREE.BufferGeometry();
    g.setAttribute('position', new THREE.BufferAttribute(pos, 3));
    g.setAttribute('aColor', new THREE.BufferAttribute(col, 3));
    g.setAttribute('aSeed', new THREE.BufferAttribute(seed, 1));
    var m = new THREE.ShaderMaterial({
        uniforms: { uTime: { value: 0 }, uFade: { value: 1 } },
        vertexShader: galaxyParticleVS,
        fragmentShader: galaxyParticleFS,
        transparent: true,
        depthWrite: false,
        blending: THREE.AdditiveBlending
    });
    var pts = new THREE.Points(g, m);
    pts.frustumCulled = false;
    pts.raycast = function () {};
    return pts;
};
