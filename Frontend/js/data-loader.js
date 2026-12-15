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

// --- Allah lafzı: kamış kalem (geniş uçlu) hat modeli ---
// Her vuruş, denetim noktalarından geçen yumuşak bir eğridir (merkezcil Catmull-Rom); yıldızlar eğri
// boyunca yay uzunluğuna göre eşit aralıkla dizilir. Kalınlık gerçek hattaki gibi doğar: eğik kesilmiş
// kalem ucu (nib) sabit açıyla tutulur, vuruşun yönü değiştikçe çizgi kendiliğinden kalınlaşıp incelir;
// serbest uçlar sivrilir. Birim: 1 = S; yazı sırası sağdan sola (elif, lâm, lâm + he, şedde, hançer elif).
var ALLAH_HAT = {
    S: 3000000,
    nib: 40 * Math.PI / 180,   // kalem ağzının yatayla açısı
    ox: -0.4, oy: -6.6,        // sözcüğü sahne merkezine oturtan kaydırma
    depth: 0.28,               // z yönünde hafif kalınlık (kalem genişliğine oranla)
    strokes: [
        // w: kalem genişliği · t0/t1: baştaki/sondaki sivrilme boyu (0 = kalemin eğik kesik ağzı)
        { w: 1.25, t0: 0, t1: 2.6, pts: [[7.15, 11.0], [7.0, 8.2], [6.86, 5.2], [6.66, 2.4], [6.2, 0.45], [5.35, -0.55]] },                       // elif
        { w: 1.25, t0: 0, t1: 0.9, pts: [[3.75, 11.9], [3.66, 8.6], [3.58, 5.4], [3.42, 2.7], [2.95, 0.85], [2.0, 0.02], [1.05, 0.28], [0.62, 1.15]] }, // 1. lâm + bağ kâsesi
        { w: 1.25, t0: 0, t1: 1.6, pts: [[0.78, 11.5], [0.7, 8.3], [0.62, 5.2], [0.46, 2.6], [0.0, 0.85], [-0.95, 0.12], [-1.85, 0.75], [-2.5, 2.05], [-3.55, 3.3], [-5.0, 3.55], [-6.3, 2.6], [-6.6, 1.05], [-5.75, -0.3], [-4.3, -0.75], [-2.95, -0.35], [-2.2, 0.5]] }, // 2. lâm + he'nin yuvarlak gözü
        { w: 0.42, t0: 0.25, t1: 0.35, pts: [[3.3, 14.05], [3.12, 13.3], [2.72, 13.02], [2.38, 13.45], [2.2, 13.95], [2.0, 13.4], [1.62, 13.02], [1.22, 13.35], [1.05, 14.1]] }, // şedde
        { w: 0.42, t0: 0, t1: 0.7, pts: [[2.3, 16.6], [2.22, 15.7], [2.1, 14.75]] }                                                                // hançer elif
    ]
};
var buildAllahPath = () => {
    var H = ALLAH_HAT, nx = Math.cos(H.nib), ny = Math.sin(H.nib);
    var cum = [0], total = 0;
    var curves = H.strokes.map(st => {
        var c = new THREE.CatmullRomCurve3(st.pts.map(p => new THREE.Vector3(p[0], p[1], 0)), false, 'centripetal');
        c.arcLengthDivisions = 600;
        var len = c.getLength();
        total += len * st.w;               // ince kalemle yazılan işaretlere genişliğiyle orantılı pay
        cum.push(total);
        return { c: c, len: len, st: st };
    });
    var _p = new THREE.Vector3(), _t = new THREE.Vector3();
    var ease = v => { v = Math.max(0, Math.min(1, v)); return v * v * (3 - 2 * v); };
    // e ∈ [0,total]: yazı boyunca konum · a: kalem ağzı boyunca (−0.5..0.5) · b: çizgiye dik ince pay · c: derinlik
    var point = (e, a, b, c) => {
        var i = 0;
        while (i < curves.length - 1 && e >= cum[i + 1]) i++;
        var k = curves[i], st = k.st;
        var u = Math.max(0, Math.min(1, (e - cum[i]) / (k.len * st.w)));
        k.c.getPointAt(u, _p); k.c.getTangentAt(u, _t);
        var d = u * k.len, taper = 1;
        if (st.t0 > 0) taper = Math.min(taper, 0.1 + 0.9 * ease(d / st.t0));
        if (st.t1 > 0) taper = Math.min(taper, 0.1 + 0.9 * ease((k.len - d) / st.t1));
        var w = st.w * taper, hair = 0.14 * st.w * taper;   // hair: kalem yönünde giden kıl inceliğindeki yerlerde taban kalınlık
        return {
            x: (_p.x + nx * a * w - _t.y * b * hair + H.ox) * H.S,
            y: (_p.y + ny * a * w + _t.x * b * hair + H.oy) * H.S,
            z: c * w * H.depth * H.S
        };
    };
    return { total: total, point: point };
};

// --- Nüzul Sarmalı ---
// Sure başına nüzul (iniş) sırası ve Mekkî/Medenî ayrımı. Uygulama verisinde yok; buraya gömülü.
// Kaynak: Tanzil Quran Metadata ver 1.0 (tanzil.net/res/text/metadata/quran-data.js, QuranData.Sura
// dizisinin 'order' ve 'type' alanları) — © 2008-2009 Tanzil.info, CC BY 3.0. Elle yazılmadı, dosyadan üretildi.
// QURAN_NUZUL_ORDER[sure - 1] = nüzul sırası (1..114) · QURAN_MEDINAN = Medenî sureler (kalan 86 sure Mekkî)
var QURAN_NUZUL_ORDER = [
    5, 87, 89, 92, 112, 55, 39, 88, 113, 51, 52, 53, 96, 72, 54, 70, 50, 69, 44,
    45, 73, 103, 74, 102, 42, 47, 48, 49, 85, 84, 57, 75, 90, 58, 43, 41, 56, 38,
    59, 60, 61, 62, 63, 64, 65, 66, 95, 111, 106, 34, 67, 76, 23, 37, 97, 46, 94,
    105, 101, 91, 109, 110, 104, 108, 99, 107, 77, 2, 78, 79, 71, 40, 3, 4, 31, 98,
    33, 80, 81, 24, 7, 82, 86, 83, 27, 36, 8, 68, 10, 35, 26, 9, 11, 12, 28,
    1, 25, 100, 93, 14, 30, 16, 13, 32, 19, 29, 17, 15, 18, 114, 6, 22, 20, 21
];
var QURAN_MEDINAN = [2, 3, 4, 5, 8, 9, 13, 22, 24, 33, 47, 48, 49, 55, 57, 58, 59, 60, 61, 62, 63, 64, 65, 66, 76, 98, 99, 110];
// Çift sarmal: eksen X boyunca; 0. iplik Mekkî, 1. iplik Medenî (yarım tur kaydırılmış).
// Her iplikte sureler kendi içinde nüzul sırasıyla, ipliğin başından sonuna eşit aralıkla dizilir.
var NUZUL = { length: 40000000, radius: 5000000, turns: 3, rotPeriod: 180 };   // rotPeriod: 1× hızda bir tam dönüş (sn)
var nuzulHelixPoint = (strand, t) => {
    var phi = t * NUZUL.turns * Math.PI * 2 + strand * Math.PI;
    return { x: (t - 0.5) * NUZUL.length, y: Math.cos(phi) * NUZUL.radius, z: Math.sin(phi) * NUZUL.radius, phi: phi };
};

// --- Sure Sıradağı ---
// Sureler Mushaf sırasıyla hafif kıvrılan bir sırt boyunca; zirve yüksekliği = ayet sayısı × perAyah.
// Ayetler zirveden (sure güneşi) eteğe doğru sırayla iner, sırta dik üçgen bir yamaç oluşturur.
var RIDGE = { length: 38000000, sway: 2500000, waves: 1.5, perAyah: 32000, slope: 0.45, thick: 150000, base: -1500000 };

// Dünya-Ay ölçeği: Dünya r=6371km, Ay r=1737km (0.27×), mesafe=384400km (60×Dünya r)
// Sure (Dünya) = 1500, Ayet (Ay) = 400, yörünge mesafesi = 45000 (30×sure r)
var calcLayoutPositions = (surahIds, layoutType, ayahCounts) => {
    var _rng = makeLayoutRng('surah:' + layoutType);
    var surahPosMap = {};
    var ayahScatterR, scatterThickness;
    var ayahPos = null;   // (sure, ayetNo, toplam) → konum; yalnızca kendi ayet düzenini kuran yerleşimlerde
    ayahCounts = ayahCounts || {};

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
            // Hat: yumuşak eğrili vuruşlar + geniş uçlu kalem modeli (bkz. ALLAH_HAT / buildAllahPath).
            // Yazı baştan sona tek bir şerit sayılır; her sure, ayet sayısıyla orantılı bir dilim alır.
            // Sure güneşi dilimin başında, vuruşun tam ortasında; ayetleri dilimi kalem genişliğince doldurur.
            ayahScatterR = 0; scatterThickness = 0;
            var hat = buildAllahPath();
            var hatRng = makeLayoutRng('allah-hat');
            var wSum = 0, wAcc = 0, hatSeg = {};
            surahIds.forEach(sid => { wSum += (ayahCounts[sid] || 1) + 12; });
            surahIds.forEach(sid => {
                var w = (ayahCounts[sid] || 1) + 12;   // +12: kısa sureler de güneşleri üst üste binmeyecek kadar yer alsın
                hatSeg[sid] = [wAcc / wSum * hat.total, (wAcc + w) / wSum * hat.total];
                wAcc += w;
                surahPosMap[sid] = hat.point(hatSeg[sid][0], 0, 0, 0);
            });
            ayahPos = (sid, ayahNum, total) => {
                var sg = hatSeg[sid];
                return hat.point(sg[0] + (sg[1] - sg[0]) * (ayahNum - 1) / total, hatRng() - 0.5, hatRng() - 0.5, hatRng() - 0.5);
            };
            break;
        }
        case 'nuzul': {
            // Nüzul Sarmalı: sureler iniş sırasıyla çift sarmalda (Mekkî iplik / Medenî iplik);
            // ayetler Sarmal Gökada'daki gibi ayçiçeği diski, disk sarmalın dışına bakar.
            ayahScatterR = 0; scatterThickness = 0;
            var strands = [[], []];
            surahIds.forEach(sid => {
                var no = parseInt(sid);
                strands[QURAN_MEDINAN.indexOf(no) >= 0 ? 1 : 0].push({ sid: sid, order: QURAN_NUZUL_ORDER[no - 1] || (200 + no) });
            });
            strands.forEach((list, si) => {
                list.sort((a, b) => a.order - b.order);
                list.forEach((it, k) => { surahPosMap[it.sid] = nuzulHelixPoint(si, list.length > 1 ? k / (list.length - 1) : 0.5); });
            });
            ayahPos = (sid, ayahNum) => {
                var sp = surahPosMap[sid], j = ayahNum - 1;
                var rr = SPIRAL.ayahStep * Math.sqrt(j + 1.5);
                var th = j * 2.399963229728653 + parseInt(sid) * 0.7;
                var a = Math.cos(th) * rr, b = Math.sin(th) * rr;   // a: eksen (X) boyunca, b: sarmala teğet
                return { x: sp.x + a, y: sp.y - Math.sin(sp.phi) * b, z: sp.z + Math.cos(sp.phi) * b };
            };
            break;
        }
        case 'ridge': {
            // Sure Sıradağı: Mushaf sırasıyla kıvrılan sırt; zirve yüksekliği ayet sayısıyla orantılı.
            ayahScatterR = 0; scatterThickness = 0;
            var ridgeRng = makeLayoutRng('ridge-body');
            var rk = RIDGE.waves * Math.PI * 2;
            surahIds.forEach((sid, sIdx) => {
                var t = surahIds.length > 1 ? sIdx / (surahIds.length - 1) : 0.5;
                var h = (ayahCounts[sid] || 1) * RIDGE.perAyah;
                var tz = Math.cos(t * rk) * RIDGE.sway * rk / RIDGE.length, tl = Math.sqrt(1 + tz * tz);   // sırtın teğeti (x,z)
                surahPosMap[sid] = { x: (t - 0.5) * RIDGE.length, y: RIDGE.base + h, z: Math.sin(t * rk) * RIDGE.sway, h: h, tx: 1 / tl, tz: tz / tl };
            });
            ayahPos = (sid, ayahNum, total) => {
                var sp = surahPosMap[sid];
                var f = total > 1 ? (ayahNum - 1) / (total - 1) : 1;
                var d = Math.sqrt(f) * sp.h;                                   // zirveden iniş; karekök: yamaçta eşit yoğunluk
                var lat = (ridgeRng() * 2 - 1) * d * RIDGE.slope;              // sırta dik açılma (aşağı indikçe genişler)
                var along = (ridgeRng() * 2 - 1) * RIDGE.thick * Math.sqrt(f); // sırt boyunca ince kalınlık
                return { x: sp.x - sp.tz * lat + sp.tx * along, y: sp.y - d, z: sp.z + sp.tx * lat + sp.tz * along };
            };
            break;
        }
    }
    return { surahPosMap, ayahScatterR, scatterThickness, ayahPos };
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
var cancelLayoutMorph = () => {
    if (!layoutMorph) return;
    if (layoutMorph.pts) { scene.remove(layoutMorph.pts); layoutMorph.pts.geometry.dispose(); layoutMorph.pts.material.dispose(); }
    layoutMorph = null;
};
var startLayoutMorph = (oldPos) => {
    cancelLayoutMorph();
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

var getLayoutLabel = (type) => { var icons = { spiral: '🌀', galaxy: '🌌', nebula: '🌫️', cube: '📦', sphere: '🔮', allah: '🕋', nuzul: '🧬', ridge: '⛰️' }; return (icons[type] || '') + ' ' + (type === 'allah' ? 'الله' : t('layout.' + type)); };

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

var makeAyahGeometry = () => perfMode === 'low' ? new THREE.SphereGeometry(400, 12, 10) : new THREE.SphereGeometry(400, 32, 24);

var processData = (data) => {
    if (!data || !data.nodes) return;
    cancelLayoutMorph();   // süren geçiş eski hedefleri yeni sahneye yazmasın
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
    var layout = calcLayoutPositions(surahIds, currentLayout, surahAyahCounts);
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
            if (layout.ayahPos) {
                // Yerleşim ayet konumunu kendisi verir (Allah hattı, Nüzul Sarmalı, Sure Sıradağı)
                var ap = layout.ayahPos(surahNum, ayahNum, totalAyahs);
                node.x = ap.x; node.y = ap.y; node.z = ap.z;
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
    // Yeni yerleşimlerde kök çizgileri dar bir hacimde üst üste biner; biçim (sarmal / sırt) okunsun diye daha soluk
    if (currentLayout === 'nuzul') lineOpacity = 0.004;
    else if (currentLayout === 'ridge') lineOpacity = 0.006;
    lineSegments = new THREE.LineSegments(lG, new THREE.LineBasicMaterial({ vertexColors: true, transparent: true, opacity: lineOpacity, blending: THREE.AdditiveBlending, depthWrite: false }));
    lineSegments.renderOrder = 1; scene.add(lineSegments);

    // Ayet küreleri (surah rengine göre renk + GLSL animasyon)
    // Yüksek kalitede yakından köşeli görünmesin diye daha çok dilim; düşük modda hafif geometri
    var ayahGeo = makeAyahGeometry();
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
    if (selCorona) { scene.remove(selCorona); selCorona.geometry.dispose(); selCorona.material.dispose(); }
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
