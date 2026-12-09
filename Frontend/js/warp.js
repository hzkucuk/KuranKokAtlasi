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

var _lastFrameTime = 0;
var _fpsFrames = 0;
var _fpsTime = 0;
var animate = (now) => {
    requestAnimationFrame(animate);
    if (!now) now = performance.now();
    var dt = _lastFrameTime ? Math.min((now - _lastFrameTime) * 0.001, 0.05) : 0.016;
    _lastFrameTime = now;
    if (introWarp) {
        introWarpTime += dt;
        var dur = 2.0;
        var p = Math.min(introWarpTime / dur, 1);
        var sp;
        if (p < 0.3) sp = Math.pow(p / 0.3, 3);
        else if (p < 0.7) sp = 1.0;
        else sp = Math.pow((1 - p) / 0.3, 2);
        var spd = 1 + sp * 120;
        if (warpMesh) {
            warpMesh.visible = true;
            warpMesh.material.uniforms.uSpeed.value = spd;
            warpMesh.material.uniforms.uTime.value += dt * spd * 0.1;
            warpMesh.material.uniforms.uSwirl.value = sp * 0.15;
        }
        if (warpBlurPass) {
            warpBlurPass.enabled = perfMode !== 'low' && p < 1 && sp > 0.01;
            warpBlurPass.uniforms.uStrength.value = sp * 0.7;
            warpBlurPass.uniforms.uFlash.value = 0;
            warpBlurPass.uniforms.uTunnel.value = sp * 0.15;
        }
        if (warpBg) {
            var exitFlash = 0;
            if (p > 0.8 && p < 0.95) {
                exitFlash = Math.sin(((p - 0.8) / 0.15) * Math.PI) * 0.6;
            }
            warpBg.visible = (exitFlash > 0.01);
            warpBg.material.uniforms.uAlpha.value = 0;
            warpBg.material.uniforms.uFlash.value = exitFlash;
        }
        if (p >= 1) {
            introWarp = false;
            if (warpBlurPass) warpBlurPass.enabled = false;
            if (warpMesh) {
                warpMesh.visible = false;
                warpMesh.material.uniforms.uSpeed.value = 0;
                warpMesh.material.uniforms.uTime.value = 0;
                warpMesh.material.uniforms.uSwirl.value = 0;
            }
            if (warpBg) {
                warpBg.visible = false;
                warpBg.material.uniforms.uAlpha.value = 0;
                warpBg.material.uniforms.uFlash.value = 0;
            }
        }
    }
    if (warpActive) {
        // ═══════════════════════════════════════════════════════════════
        // IŞIK HIZI: tek zaman çizelgesi (saniye)
        //  1 Hazırlık  0.00–0.55  yıldızlar gerilir, kamera hafif geri çekilir
        //  2 Sıçrama   0.55–0.70  ani hızlanma, FOV tekmesi, parlama, sarsıntı
        //  3 Tünel     0.70–1.65  tam hız, radyal bulanıklık + mavi tünel ışığı
        //  4 Çıkış     1.65–1.85  çizgiler geri çekilir, fren parlaması
        //  5 Yerleşme  1.85–2.50  FOV ve kamera sönümlenerek oturur
        // ═══════════════════════════════════════════════════════════════
        warpProgress += dt;
        var T = warpProgress;
        var T1 = 0.55, T2 = 0.70, T3 = 1.65, T4 = 1.85, T5 = 2.5;
        var sm = function (x) { x = Math.min(Math.max(x, 0), 1); return x * x * (3 - 2 * x); };
        var spd = 0, fov = 65, cp = 0, blur = 0, flash = 0, tunnel = 0, swirl = 0, over = 0, t;
        warpShakeX = 0; warpShakeY = 0;
        if (T < T1) {
            warpPhase = 1;
            t = T / T1;
            spd = Math.pow(t, 3) * 0.06;
            fov = 65 - sm(t) * 7;
            cp = -0.015 * sm(t);
            blur = 0.12 * t;
        } else if (T < T2) {
            warpPhase = 2;
            t = (T - T1) / (T2 - T1);
            spd = 0.06 + Math.pow(t, 0.35) * 0.94;
            fov = 58 + Math.pow(t, 0.5) * 26;
            cp = -0.015 + 0.06 * t * t;
            blur = 0.12 + 0.88 * Math.pow(t, 0.5);
            flash = Math.sin(t * Math.PI) * 0.35;
            swirl = 0.2 * t;
            warpShakeX = (Math.sin(t * 71.0) * 0.6 + Math.sin(t * 130.0) * 0.4) * (1.0 - t) * 260;
            warpShakeY = (Math.cos(t * 89.0) * 0.5 + Math.cos(t * 110.0) * 0.4) * (1.0 - t) * 170;
        } else if (T < T3) {
            warpPhase = 3;
            t = (T - T2) / (T3 - T2);
            spd = 1;
            fov = 84 - 4 * Math.sin(t * Math.PI);
            cp = 0.045 + 0.925 * sm(t);
            blur = 1;
            tunnel = sm(t * 4) * (1 - sm((t - 0.8) * 5)) * 0.22;
            swirl = 0.2;
        } else if (T < T4) {
            warpPhase = 4;
            t = (T - T3) / (T4 - T3);
            spd = Math.pow(1 - t, 2.2);
            fov = 80 - sm(t) * 21;
            cp = 0.97 + 0.03 * sm(t);
            blur = 1 - t * 0.9;
            flash = Math.sin(t * Math.PI) * 0.25;
            swirl = 0.2 * (1 - t);
        } else {
            warpPhase = 5;
            t = Math.min((T - T4) / (T5 - T4), 1);
            fov = 59 + 6 * (1 - Math.pow(1 - t, 3));
            cp = 1;
            over = 0.17 * warpEnd.distanceTo(warpTarget) * Math.sin(t * Math.PI) * Math.pow(1 - t, 1.5);
            blur = 0.1 * (1 - t);
        }

        if (warpQuiet) {
            // Sessiz uçuş: çizgi, bulanıklık, parlama, sarsıntı yok; FOV sabit
            spd = 0; blur = 0; flash = 0; tunnel = 0; swirl = 0; fov = 65;
            warpShakeX = 0; warpShakeY = 0;
            var q = Math.min(T / T4, 1);
            cp = q * q * (3 - 2 * q);
            if (T >= T4) { cp = 1; }
            over = 0;
        }
        warpSpeed = 1 + spd * 350;
        if (warpMesh) {
            warpMesh.visible = spd > 0.001;
            warpMesh.material.uniforms.uSpeed.value = warpSpeed;
            warpMesh.material.uniforms.uTime.value += dt * warpSpeed * 0.1;
            warpMesh.material.uniforms.uSwirl.value = swirl;
        }
        // Yüksek modda bulanıklık/parlama/tünel post-pass'te; düşük modda yalnız sade parlama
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
            warpBg.material.uniforms.uFlash.value = flash * 0.6;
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
            if (warpMesh) {
                warpMesh.visible = false;
                warpMesh.material.uniforms.uSpeed.value = 0;
                warpMesh.material.uniforms.uTime.value = 0;
                warpMesh.material.uniforms.uSwirl.value = 0;
            }
            if (warpBlurPass) warpBlurPass.enabled = false;
            if (warpBg) { warpBg.visible = false; warpBg.material.uniforms.uFlash.value = 0; }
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
        // Warp mesh'lerini bloom'dan hariç tut
        // Bulanıklık açıkken çizgiler de sahneyle birlikte bulanıklaşsın: hepsi composer'dan geçer
        if (warpBlurPass && warpBlurPass.enabled) { composer.render(); return; }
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
