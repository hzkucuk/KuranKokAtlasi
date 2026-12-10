// quiet: açılışta / yerleşim değişiminde parlamasız, yumuşak uçuş (ışık hızı efekti yok)
var warpTo = (node, quiet) => {
    if(!node) return;
    warpQuiet = !!quiet;
    hideTooltip();
    warpActive = true; warpProgress = 0; warpDrift = false; controls.enabled = false;
    warpStart.copy(camera.position); warpTarget.set(node.x, node.y, node.z);
    // Ayet küresi (r=400) sure güneşinden (r=1500) küçük: kamera orantılı yaklaşır, ikisi de aynı boyda görünür
    var _isSurahStart = String(node.id).split(':')[1] === '1';
    var _k = _isSurahStart ? 1 : 0.45;
    warpEnd.set(node.x + 4000 * _k, node.y + 8000 * _k, node.z + 12000 * _k);
    warpDriftDir.copy(warpEnd).sub(warpStart).normalize();
    // Sol panel ışık hızı sırasında kapalı kalır, varınca açılır (efekt yarım kalmasın)
    var _panel = document.getElementById('hud-panel');
    if (_panel && _panel.classList.contains('hud-open') && typeof closeHUD === 'function') closeHUD();
    warpPendingHud = node;
    try { localStorage.setItem('sgx_last_node', node.id); } catch(e) {}
};
window.warpToId = (id) => { var t = nodes.find(n => n.id === id); if(t) warpTo(t); };

// ═══ IŞIK HIZI AYARLARI (hızlı ince ayar için tek yer) ═══
var WARP_FX = {
    // Zaman çizelgesi (saniye): hazırlık | sıçrama | tünel | çıkış | yerleşme
    T1: 0.55, T2: 0.72, T3: 1.60, T4: 1.88, T5: 2.5,
    stretchAntic: 0.030,  // hazırlıkta çizgi boyu (noktalar hafifçe uzar)
    stretchMax:   0.50,   // tam hızda çizgi boyu (derinlik birimi; büyüdükçe çizgiler uzar)
    velRest:      0.02,   // dururken yıldızların süzülme hızı (derinlik/sn)
    velAntic:     0.12,   // hazırlık sonunda hız
    velMax:       1.50,   // tünelde akış hızı
    gain:         1.0,    // çizgi parlaklığı çarpanı
    blurPeak:     0.60,   // sıçrama anındaki radyal bulanıklık (yalnız sahne; çizgiler bulanmaz)
    blurCruise:   0.28,   // tünel boyunca bulanıklık
    flash:        0.14,   // sıçrama anındaki tek, yumuşak parlama (0 = hiç)
    tunnel:       0.09,   // kenarlardaki mavi tünel ışığı
    shake:        0.4,    // sıçrama sarsıntısı çarpanı
    fovKick:      84,     // tünelde görüş açısı (dinlenme 65)
    introDur:     2.0     // açılış efektinin süresi
};
// ═══ GEÇİŞ BİÇİMLERİ (Ayarlar > 🌌 menüsünden seçilir) ═══
// Her biçim WARP_FX'in temel değerlerinin üzerine yazılır.
var WARP_BASE = Object.assign({}, WARP_FX);
var WARP_STYLES = {
    // A Klasik uzama: noktalar gerilir, bir anda çizgi; çıkışta hızla kısalır. Parlama yok.
    A: { flash: 0, tunnel: 0.05, blurPeak: 0.45, blurCruise: 0.18 },
    // B Mavi tünel: daha uzun çizgiler, belirgin mavi tünel ışığı, biraz daha bulanık
    B: { stretchMax: 0.58, velMax: 1.65, gain: 1.1, flash: 0.06, tunnel: 0.24, blurPeak: 0.55, blurCruise: 0.36, T2: 0.75, T4: 1.92 },
    // C Sert sıçrama: uzun gerilme, çok kısa vuruş, tek yumuşak parlama, sert çıkış
    C: { T1: 0.75, T2: 0.80, T3: 1.62, T4: 1.74, stretchAntic: 0.06, stretchMax: 0.62, velMax: 1.8, flash: 0.22, tunnel: 0.10, blurPeak: 0.70, shake: 0.65, fovKick: 88 },
    // D Sakin geçiş: kısa çizgiler, yumuşak hızlanma/yavaşlama, parlama ve sarsıntı yok denecek kadar az
    D: { T1: 0.60, T2: 0.88, T3: 1.55, T4: 1.98, stretchMax: 0.32, velMax: 1.0, gain: 0.8, flash: 0, tunnel: 0.03, blurPeak: 0.30, blurCruise: 0.12, shake: 0.12, fovKick: 76 }
};
var WARP_SLOW = 0.4;   // ağır çekim hızı (0.4 = 2.5 kat yavaş)
var warpStyle = 'A', warpSlow = false;
try { warpStyle = localStorage.getItem('sgx_warp_style') || 'A'; warpSlow = localStorage.getItem('sgx_warp_slow') === '1'; } catch(e) {}
if (!WARP_STYLES[warpStyle]) warpStyle = 'A';
var _syncWarpMenu = () => {
    document.querySelectorAll('[data-warp-style]').forEach(function(b) { b.classList.toggle('active', b.dataset.warpStyle === warpStyle); });
    var sb = document.getElementById('warp-slow-btn');
    if (sb) { sb.classList.toggle('active', warpSlow); sb.setAttribute('aria-pressed', warpSlow); }
};
var setWarpStyle = (k) => {
    if (!WARP_STYLES[k]) return;
    warpStyle = k;
    Object.keys(WARP_FX).forEach(function(key) { WARP_FX[key] = WARP_BASE[key]; });
    Object.assign(WARP_FX, WARP_STYLES[k]);
    try { localStorage.setItem('sgx_warp_style', k); } catch(e) {}
    _syncWarpMenu();
};
var toggleWarpSlow = () => {
    warpSlow = !warpSlow;
    try { localStorage.setItem('sgx_warp_slow', warpSlow ? '1' : '0'); } catch(e) {}
    _syncWarpMenu();
};
setWarpStyle(warpStyle);
document.addEventListener('DOMContentLoaded', _syncWarpMenu);

// Çizgi katmanını sürer: vel = akış hızı, stretch = çizgi boyu (0 = nokta), alpha = görünürlük, spdN = 0..1 hız
var _warpDrive = (dt, vel, stretch, alpha, spdN) => {
    if (!warpMesh) return;
    var u = warpMesh.material.uniforms;
    warpMesh.visible = alpha > 0.003;
    u.uTime.value = (u.uTime.value + dt * vel) % 1;
    u.uStretch.value = stretch;
    u.uAlpha.value = alpha;
    u.uSpeed.value = spdN;
    u.uGain.value = WARP_FX.gain;
};
var _warpOff = () => {
    if (warpMesh) {
        var u = warpMesh.material.uniforms;
        warpMesh.visible = false;
        u.uStretch.value = 0; u.uAlpha.value = 0; u.uSpeed.value = 0;
    }
    if (warpBlurPass) warpBlurPass.enabled = false;
    if (warpBg) { warpBg.visible = false; warpBg.material.uniforms.uAlpha.value = 0; warpBg.material.uniforms.uFlash.value = 0; }
};

var _lastFrameTime = 0;
var _fpsFrames = 0;
var _fpsTime = 0;
var animate = (now) => {
    requestAnimationFrame(animate);
    if (!now) now = performance.now();
    var dt = _lastFrameTime ? Math.min((now - _lastFrameTime) * 0.001, 0.05) : 0.016;
    _lastFrameTime = now;
    if (introWarp) {
        // Açılış: noktalar belirir → çizgiye uzar → akar → noktaya büzülür → söner (parlama yok)
        introWarpTime += dt;
        var ip = Math.min(introWarpTime / WARP_FX.introDur, 1);
        var ist, ial = 1;
        if (ip < 0.30) { var ia = ip / 0.30; ist = ia * ia * ia; ial = Math.min(ip / 0.08, 1); }
        else if (ip < 0.62) ist = 1;
        else if (ip < 0.82) ist = Math.pow(1 - (ip - 0.62) / 0.20, 3);
        else { ist = 0; ial = 1 - (ip - 0.82) / 0.18; }
        _warpDrive(dt, WARP_FX.velRest + ist * WARP_FX.velMax * 0.8, ist * WARP_FX.stretchMax * 0.8, ial, ist);
        if (warpBlurPass) {
            warpBlurPass.enabled = perfMode !== 'low' && ist > 0.02;
            warpBlurPass.uniforms.uStrength.value = ist * WARP_FX.blurCruise;
            warpBlurPass.uniforms.uFlash.value = 0;
            warpBlurPass.uniforms.uTunnel.value = ist * WARP_FX.tunnel;
        }
        if (warpBg) warpBg.visible = false;
        if (ip >= 1) { introWarp = false; _warpOff(); }
    }
    if (warpActive) {
        // ═══════════════════════════════════════════════════════════════
        // IŞIK HIZI: tek zaman çizelgesi (saniye; değerler WARP_FX'te)
        //  1 Hazırlık  0.00–T1  yıldız noktaları belirir, hafifçe uzar; kamera biraz geri çekilir
        //  2 Sıçrama   T1–T2    noktalar hızla çizgiye uzar, FOV tekmesi, tek yumuşak parlama
        //  3 Tünel     T2–T3    tam hız: çizgiler akar; sahnede hafif radyal bulanıklık
        //  4 Çıkış     T3–T4    çizgiler noktaya büzülür (ease-out)
        //  5 Yerleşme  T4–T5    noktalar söner, FOV ve kamera oturur
        // ═══════════════════════════════════════════════════════════════
        // Ağır çekim seçeneği: efektli sıçrama yavaşlar (sessiz uçuş etkilenmez)
        var wdt = (warpSlow && !warpQuiet) ? dt * WARP_SLOW : dt;
        warpProgress += wdt;
        var T = warpProgress;
        var FX = WARP_FX;
        var T1 = FX.T1, T2 = FX.T2, T3 = FX.T3, T4 = FX.T4, T5 = FX.T5;
        var sm = function (x) { x = Math.min(Math.max(x, 0), 1); return x * x * (3 - 2 * x); };
        var fk = FX.fovKick;
        var spd = 0, fov = 65, cp = 0, blur = 0, flash = 0, tunnel = 0, over = 0, t;
        var vel = FX.velRest, stretch = 0, alpha = 1;
        warpShakeX = 0; warpShakeY = 0;
        if (T < T1) {
            warpPhase = 1;
            t = T / T1;
            alpha = sm(t / 0.35);                         // noktalar belirir
            stretch = FX.stretchAntic * Math.pow(t, 2.5); // sonra hafifçe gerilir
            vel = FX.velRest + (FX.velAntic - FX.velRest) * t * t;
            spd = 0.06 * t * t * t;
            fov = 65 - sm(t) * 7;
            cp = -0.015 * sm(t);
        } else if (T < T2) {
            warpPhase = 2;
            t = (T - T1) / (T2 - T1);
            var e2 = t * t;                               // ivmelenen uzama: fırlama hissi
            stretch = FX.stretchAntic + (FX.stretchMax - FX.stretchAntic) * e2;
            vel = FX.velAntic + (FX.velMax - FX.velAntic) * e2;
            spd = 0.06 + 0.94 * e2;
            fov = 58 + Math.pow(t, 0.6) * (fk - 58);
            cp = -0.015 + 0.06 * t * t;
            blur = FX.blurPeak * t;
            flash = FX.flash * Math.pow(Math.sin(t * Math.PI), 2);
            warpShakeX = (Math.sin(t * 71.0) * 0.6 + Math.sin(t * 130.0) * 0.4) * (1.0 - t) * 260 * FX.shake;
            warpShakeY = (Math.cos(t * 89.0) * 0.5 + Math.cos(t * 110.0) * 0.4) * (1.0 - t) * 170 * FX.shake;
        } else if (T < T3) {
            warpPhase = 3;
            t = (T - T2) / (T3 - T2);
            stretch = FX.stretchMax;
            vel = FX.velMax;
            spd = 1;
            fov = fk - 4 * Math.sin(t * Math.PI);
            cp = 0.045 + 0.925 * sm(t);
            blur = FX.blurCruise + (FX.blurPeak - FX.blurCruise) * (1 - sm(t * 4));
            tunnel = sm(t * 4) * (1 - sm((t - 0.8) * 5)) * FX.tunnel;
        } else if (T < T4) {
            warpPhase = 4;
            t = (T - T3) / (T4 - T3);
            var e4 = (1 - t) * (1 - t);                   // hızlı başlar, noktaya yumuşak oturur
            stretch = FX.stretchMax * e4;
            vel = FX.velRest + (FX.velMax - FX.velRest) * (1 - t) * (1 - t);
            spd = e4;
            fov = fk - sm(t) * (fk - 59);
            cp = 0.97 + 0.03 * sm(t);
            blur = FX.blurCruise * (1 - t) * (1 - t);
        } else {
            warpPhase = 5;
            t = Math.min((T - T4) / (T5 - T4), 1);
            alpha = 1 - sm(t / 0.7);                      // noktalar söner
            vel = FX.velRest * (1 - t);
            fov = 59 + 6 * (1 - Math.pow(1 - t, 3));
            cp = 1;
            over = 0.17 * warpEnd.distanceTo(warpTarget) * Math.sin(t * Math.PI) * Math.pow(1 - t, 1.5);
        }

        if (warpQuiet) {
            // Sessiz uçuş: çizgi, bulanıklık, parlama, sarsıntı yok; FOV sabit
            spd = 0; blur = 0; flash = 0; tunnel = 0; fov = 65; alpha = 0; stretch = 0;
            warpShakeX = 0; warpShakeY = 0;
            var q = Math.min(T / T4, 1);
            cp = q * q * (3 - 2 * q);
            if (T >= T4) { cp = 1; }
            over = 0;
        }
        warpSpeed = 1 + spd * 350;
        _warpDrive(wdt, vel, stretch, alpha, spd);
        // Yüksek modda bulanıklık/parlama/tünel post-pass'te (yalnız sahneye); düşük modda yalnız sade parlama
        var fx = warpBlurPass && perfMode !== 'low';
        if (warpBlurPass) {
            warpBlurPass.enabled = fx && (blur > 0.001 || flash > 0.001 || tunnel > 0.001);
            warpBlurPass.uniforms.uStrength.value = blur;
            warpBlurPass.uniforms.uFlash.value = flash;
            warpBlurPass.uniforms.uTunnel.value = tunnel;
        }
        if (warpBg) {
            warpBg.visible = !fx && flash > 0.01;
            warpBg.material.uniforms.uAlpha.value = 0;
            warpBg.material.uniforms.uFlash.value = flash;
        }

        camera.fov = fov;
        camera.updateProjectionMatrix();
        camera.position.lerpVectors(warpStart, warpEnd, cp);
        if (over) camera.position.addScaledVector(warpDriftDir, over);
        camera.position.x += warpShakeX;
        camera.position.y += warpShakeY;
        controls.target.copy(warpTarget);

        if (T >= T5 || (warpQuiet && T >= T4)) {
            warpActive = false; warpQuiet = false; warpPhase = 0; controls.enabled = true;
            if (warpPendingHud) { var _n = warpPendingHud; warpPendingHud = null; showHUD(_n); }
            warpShakeX = 0; warpShakeY = 0;
            camera.position.copy(warpEnd);
            camera.fov = 65; camera.updateProjectionMatrix();
            _warpOff();
        }
    }
    if (controls) controls.update();

    var elapsed = now * 0.001;
    {
        // Surah kürelerini döndür + shader time güncelle
        surahGroups.forEach((g, i) => {
            g.children.forEach(child => {
                if (child.isMesh && child.material.uniforms && child.material.uniforms.time) {
                    child.material.uniforms.time.value = elapsed + i * 0.5;
                }
                if (child.isMesh && child.renderOrder === 2) {
                    child.rotation.y = elapsed * 0.15 + i;
                }
            });
        });

        if (selCorona && selCorona.visible) selCorona.material.uniforms.time.value = elapsed;
        if (galaxyParticles && galaxyParticles.visible) galaxyParticles.material.uniforms.uTime.value = elapsed;
        if (layoutMorph) stepLayoutMorph(dt);
        // Ayet shader time güncelle
        if (ayahMesh && ayahMesh.material.uniforms && ayahMesh.material.uniforms.time) {
            ayahMesh.material.uniforms.time.value = elapsed;
        }

        // Skybox kamerayı takip etsin (sonsuz uzak görünsün)
        if (skyMesh) skyMesh.position.copy(camera.position);

        // --- Cosmos Atmosfer Güncellemeleri ---
        if (perfMode !== 'low') {
            nebulaMeshes.forEach(function(m) {
                m.material.uniforms.uTime.value = elapsed;
                m.lookAt(camera.position);
            });
            cosmicDustLanes.forEach(function(m) {
                m.material.uniforms.uTime.value = elapsed;
                m.lookAt(camera.position);
            });
            if (spaceDust && spaceDust.material.uniforms) {
                spaceDust.material.uniforms.uTime.value = elapsed;
                spaceDust.position.copy(camera.position);
            }
        }

        // Neon beam ışınları: time uniform güncelle (enerji akış animasyonu)
        if (highlightLines) {
            highlightLines.forEach(function(m) {
                if (m.material && m.material.uniforms && m.material.uniforms.uTime) {
                    m.material.uniforms.uTime.value = elapsed;
                }
            });
        }

        var camP = camera.position;
        _labelFrame = (_labelFrame + 1) % 4;
        if (!warpActive && (perfMode !== 'low' || _labelFrame === 0)) {
            var _proj = new THREE.Vector3();
            var _shown = [];
            var _minSep = 55;
            labelSprites.forEach(s => {
                if (camP.distanceTo(s.position) > 25000) { s.visible = false; return; }
                _proj.copy(s.position).project(camera);
                if (_proj.z > 1) { s.visible = false; return; }
                var sx = (_proj.x * 0.5 + 0.5) * window.innerWidth;
                var sy = (-_proj.y * 0.5 + 0.5) * window.innerHeight;
                var tooClose = _shown.some(p => {
                    var dx = sx - p[0], dy = sy - p[1];
                    return dx * dx + dy * dy < _minSep * _minSep;
                });
                if (tooClose) { s.visible = false; }
                else { s.visible = true; _shown.push([sx, sy]); }
            });
            _labelTick++;
            syncVerseLabels(_labelTick);
        }
    }
    // FPS hesaplama (saniyede bir güncellenir)
    _fpsFrames++;
    _fpsTime += dt;
    if (_fpsTime >= 1) {
        sceneStats.fps = Math.round(_fpsFrames / _fpsTime);
        _fpsFrames = 0;
        _fpsTime = 0;
        var fpsEl = document.getElementById('stat-fps');
        if (fpsEl) fpsEl.textContent = sceneStats.fps;
        var perfEl = document.getElementById('stat-perf');
        if (perfEl) perfEl.textContent = perfMode === 'low' ? I18n.t('stats.qualityLow') : I18n.t('stats.qualityHigh');
    }
    if (composer) {
        // Çizgiler her zaman composer'dan SONRA ayrı çizilir: bloom ve radyal bulanıklık onlara dokunmaz, keskin kalır
        var _wV = warpMesh && warpMesh.visible;
        var _bV = warpBg && warpBg.visible;
        if (warpMesh) warpMesh.visible = false;
        if (warpBg) warpBg.visible = false;
        composer.render();
        // Warp'ı bloom'suz ayrı render et
        if (_wV || _bV) {
            if (warpBg) warpBg.visible = !!_bV;
            if (warpMesh) warpMesh.visible = !!_wV;
            renderer.autoClear = false;
            renderer.clearDepth();
            // Sadece warp layer'ını render et
            camera.layers.disableAll(); camera.layers.enable(1);
            renderer.render(scene, camera);
            camera.layers.enableAll();
            renderer.autoClear = true;
        }
    }
};
