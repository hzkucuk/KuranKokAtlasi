var init = () => {
    scene = new THREE.Scene(); scene.background = new THREE.Color(0x000308);
    camera = new THREE.PerspectiveCamera(65, window.innerWidth / window.innerHeight, 1, 100000000);
    renderer = new THREE.WebGLRenderer({ antialias: true, alpha: true, logarithmicDepthBuffer: true }); renderer.setSize(window.innerWidth, window.innerHeight);
    renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    document.body.appendChild(renderer.domElement);
    controls = new THREE.OrbitControls(camera, renderer.domElement); controls.enableDamping = true;

    // Milky Way panorama skybox — ters-çevrilmiş küre
    new THREE.TextureLoader().load('milkyway.jpg', function(tex) {
        var skyGeo = new THREE.SphereGeometry(50000000, 64, 32);
        var skyMat = new THREE.MeshBasicMaterial({ map: tex, side: THREE.BackSide, depthWrite: false, fog: false });
        skyMesh = new THREE.Mesh(skyGeo, skyMat);
        skyMesh.renderOrder = -1;
        scene.add(skyMesh);
    });

    // Post-processing: HDR Bloom Pipeline
    // 1) Sahne HDR olarak render edilir (tone mapping yok → renkler canlı kalır)
    // 2) Bloom yalnızca HDR parlak noktaları yakalar (rim, filament > 1.0)
    // 3) Son adımda ACES tone mapping uygulanır (renkler korunur)
    // HalfFloat hedef her GPU'da yazılabilir değil (eski Intel / yazılım render): yoksa 8 bite düşülür.
    var ext = renderer.extensions;
    var hdrOK = renderer.capabilities.isWebGL2
        ? (ext.has('EXT_color_buffer_float') || ext.has('EXT_color_buffer_half_float'))
        : (ext.has('OES_texture_half_float') && ext.has('OES_texture_half_float_linear') && ext.has('EXT_color_buffer_half_float'));
    var hdrType = hdrOK ? THREE.HalfFloatType : THREE.UnsignedByteType;
    var hdrRT = new THREE.WebGLRenderTarget(
        window.innerWidth, window.innerHeight,
        { type: hdrType }
    );
    composer = new THREE.EffectComposer(renderer, hdrRT);

    var renderScene = new THREE.RenderPass(scene, camera);
    composer.addPass(renderScene);

    bloomPass = new THREE.UnrealBloomPass(
        new THREE.Vector2(window.innerWidth, window.innerHeight),
        hdrOK ? 0.85 : 0.7,  // strength
        0.6,                 // radius
        hdrOK ? 0.9 : 0.3    // threshold: HDR'de yalnız gerçekten parlayan (yıldız, korona) bloom'a girer
    );
    // Vendored UnrealBloomPass hedeflerini 8 bit kurar; HDR'de 1.0 üstü kırpılmasın diye HalfFloat yapılır.
    if (hdrOK) {
        [bloomPass.renderTargetBright].concat(bloomPass.renderTargetsHorizontal, bloomPass.renderTargetsVertical)
            .forEach(function (rt) { rt.texture.type = THREE.HalfFloatType; });
    }
    composer.addPass(bloomPass);

    // ACES Filmic Tone Mapping — bloom'dan SONRA uygulanır
    var acesPass = new THREE.ShaderPass({
        uniforms: {
            tDiffuse: { value: null },
            exposure: { value: 0.9 }
        },
        vertexShader: `varying vec2 vUv; void main() { vUv = uv; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }`,
        fragmentShader: `
            uniform sampler2D tDiffuse;
            uniform float exposure;
            varying vec2 vUv;
            vec3 ACESFilm(vec3 x) {
                float a = 2.51; float b = 0.03;
                float c = 2.43; float d = 0.59; float e = 0.14;
                return clamp((x*(a*x+b))/(x*(c*x+d)+e), 0.0, 1.0);
            }
            void main() {
                vec4 t = texture2D(tDiffuse, vUv);
                gl_FragColor = vec4(ACESFilm(t.rgb * exposure), t.a);
            }
        `
    });
    // Işık hızı: yalnız SAHNEYE uygulanan hafif radyal bulanıklık + kenar tünel ışığı + tek yumuşak parlama.
    // Yıldız çizgileri bu geçişten GEÇMEZ (composer'dan sonra ayrı çizilir) → çizgiler keskin kalır.
    warpBlurPass = new THREE.ShaderPass({
        uniforms: {
            tDiffuse: { value: null },
            uStrength: { value: 0.0 },
            uFlash: { value: 0.0 },
            uTunnel: { value: 0.0 },
            // Biçime göre ayarlanır (warp.js setWarpStyle)
            uReach: { value: 0.20 },
            uBias: { value: 0.10 },
            uFall: { value: 0.75 },
            uChroma: { value: 0.004 },
            uTunnelCol: { value: new THREE.Vector3(0.20, 0.38, 0.85) }
        },
        vertexShader: `varying vec2 vUv; void main() { vUv = uv; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }`,
        fragmentShader: `
            uniform sampler2D tDiffuse;
            uniform float uStrength;
            uniform float uFlash;
            uniform float uTunnel;
            uniform float uReach, uBias, uFall, uChroma;
            uniform vec3 uTunnelCol;
            varying vec2 vUv;
            void main() {
                vec2 c = vUv - 0.5;
                float d = length(c);
                // Merkez net, kenara doğru artan kısa bulanıklık (en çok ~%18 kayma)
                float k = uStrength * uReach * (uBias + d);
                float ca = uStrength * uChroma * d;
                vec3 acc = vec3(0.0);
                float w = 0.0;
                for (int i = 0; i < 16; i++) {
                    float f = float(i) / 15.0;
                    vec2 uv = 0.5 + c * (1.0 - k * f);
                    vec3 s;
                    s.r = texture2D(tDiffuse, uv + c * ca).r;
                    s.g = texture2D(tDiffuse, uv).g;
                    s.b = texture2D(tDiffuse, uv - c * ca).b;
                    float wi = 1.0 - f * uFall;
                    acc += s * wi; w += wi;
                }
                vec3 col = acc / w;
                // Tünel: yalnız kenarlarda soluk mavi; merkez karanlık kalır
                col += uTunnelCol * uTunnel * smoothstep(0.22, 0.8, d);
                // Parlama: merkezde yumuşak, dar bir ışık; ekranı beyaza boğmaz
                col += vec3(0.75, 0.86, 1.0) * uFlash * exp(-d * d * 7.0);
                gl_FragColor = vec4(col, 1.0);
            }
        `
    });
    warpBlurPass.enabled = false;
    composer.addPass(warpBlurPass);
    if (typeof _applyBlurStyle === 'function') _applyBlurStyle();
    composer.addPass(acesPass);
    scene.add(new THREE.AmbientLight(0xffffff, 1.4));
    camera.position.set(0, 10000000, 20000000);

    // --- Prosedürel Nebula Bulutsuları ---
    // Sahnenin farklı bölgelerine yerleştirilmiş renkli gaz bulutsları
    var nebulaConfigs = [
        { pos: [-18000000, 8000000, -22000000], scale: 12000000, color1: [0.4, 0.1, 0.8], color2: [0.1, 0.0, 0.3], seed: 1.0, density: 1.2, rotZ: 0.3 },
        { pos: [22000000, -5000000, -15000000], scale: 10000000, color1: [0.0, 0.7, 0.8], color2: [0.0, 0.15, 0.3], seed: 2.7, density: 1.0, rotZ: -0.5 },
        { pos: [-8000000, -18000000, 16000000], scale: 14000000, color1: [0.9, 0.3, 0.1], color2: [0.3, 0.05, 0.0], seed: 4.2, density: 0.9, rotZ: 1.2 },
        { pos: [15000000, 15000000, 10000000], scale: 9000000, color1: [0.8, 0.1, 0.3], color2: [0.2, 0.0, 0.1], seed: 5.8, density: 1.1, rotZ: -0.8 },
        { pos: [-20000000, -10000000, -8000000], scale: 11000000, color1: [0.2, 0.5, 0.9], color2: [0.05, 0.1, 0.3], seed: 7.1, density: 0.8, rotZ: 0.7 },
        { pos: [5000000, 22000000, -20000000], scale: 13000000, color1: [0.6, 0.0, 0.7], color2: [0.15, 0.0, 0.2], seed: 9.3, density: 1.0, rotZ: -1.1 },
        { pos: [-15000000, 5000000, 24000000], scale: 8000000, color1: [0.1, 0.8, 0.4], color2: [0.0, 0.2, 0.1], seed: 3.5, density: 0.7, rotZ: 0.4 }
    ];
    nebulaConfigs.forEach(function(cfg) {
        var geo = new THREE.PlaneGeometry(cfg.scale, cfg.scale);
        var mat = new THREE.ShaderMaterial({
            uniforms: {
                uTime: { value: 0 },
                uColor1: { value: new THREE.Vector3(cfg.color1[0], cfg.color1[1], cfg.color1[2]) },
                uColor2: { value: new THREE.Vector3(cfg.color2[0], cfg.color2[1], cfg.color2[2]) },
                uSeed: { value: cfg.seed },
                uDensity: { value: cfg.density }
            },
            vertexShader: nebulaVS,
            fragmentShader: nebulaFS,
            transparent: true,
            depthWrite: false,
            side: THREE.DoubleSide,
            blending: THREE.AdditiveBlending
        });
        var mesh = new THREE.Mesh(geo, mat);
        mesh.position.set(cfg.pos[0], cfg.pos[1], cfg.pos[2]);
        mesh.rotation.z = cfg.rotZ;
        mesh.renderOrder = -0.5;
        scene.add(mesh);
        nebulaMeshes.push(mesh);
    });

    // --- Kozmik Toz Şeritleri (Dark Nebula) ---
    var dustLaneConfigs = [
        { pos: [10000000, -3000000, -18000000], scale: 16000000, seed: 1.5, rotZ: 0.6 },
        { pos: [-12000000, 12000000, -5000000], scale: 12000000, seed: 3.8, rotZ: -0.9 },
        { pos: [0, -20000000, 8000000], scale: 18000000, seed: 6.2, rotZ: 1.5 }
    ];
    dustLaneConfigs.forEach(function(cfg) {
        var geo = new THREE.PlaneGeometry(cfg.scale, cfg.scale * 0.4);
        var mat = new THREE.ShaderMaterial({
            uniforms: {
                uTime: { value: 0 },
                uSeed: { value: cfg.seed }
            },
            vertexShader: cosmicDustVS,
            fragmentShader: cosmicDustFS,
            transparent: true,
            depthWrite: false,
            side: THREE.DoubleSide,
            blending: THREE.NormalBlending
        });
        var mesh = new THREE.Mesh(geo, mat);
        mesh.position.set(cfg.pos[0], cfg.pos[1], cfg.pos[2]);
        mesh.rotation.z = cfg.rotZ;
        mesh.renderOrder = -0.3;
        scene.add(mesh);
        cosmicDustLanes.push(mesh);
    });

    // --- Uzay Tozu Partikülleri (Space Dust) ---
    var DUST_COUNT = 3000;
    var _dPos = new Float32Array(DUST_COUNT * 3);
    var _dCol = new Float32Array(DUST_COUNT * 3);
    var _dSiz = new Float32Array(DUST_COUNT);
    var _dPha = new Float32Array(DUST_COUNT);
    var _dBri = new Float32Array(DUST_COUNT);
    for (var di = 0; di < DUST_COUNT; di++) {
        var di3 = di * 3;
        // Kamera etrafında küresel dağılım
        var du = Math.random() * 2 - 1;
        var dphi = Math.random() * Math.PI * 2;
        var dsT = Math.sqrt(1 - du * du);
        var dr = 500000 + Math.random() * 4500000;
        _dPos[di3] = dsT * Math.cos(dphi) * dr;
        _dPos[di3 + 1] = dsT * Math.sin(dphi) * dr;
        _dPos[di3 + 2] = du * dr;
        // Renk: soğuk mavi-beyaz tonları
        var cType = Math.random();
        if (cType < 0.5) { _dCol[di3] = 0.7; _dCol[di3+1] = 0.8; _dCol[di3+2] = 1.0; }
        else if (cType < 0.75) { _dCol[di3] = 1.0; _dCol[di3+1] = 0.9; _dCol[di3+2] = 0.7; }
        else { _dCol[di3] = 0.9; _dCol[di3+1] = 0.95; _dCol[di3+2] = 1.0; }
        _dSiz[di] = 80 + Math.random() * 300;
        _dPha[di] = Math.random();
        _dBri[di] = 0.3 + Math.random() * 0.7;
    }
    var dustGeom = new THREE.BufferGeometry();
    dustGeom.setAttribute('position', new THREE.BufferAttribute(_dPos, 3));
    dustGeom.setAttribute('color', new THREE.BufferAttribute(_dCol, 3));
    dustGeom.setAttribute('aSize', new THREE.BufferAttribute(_dSiz, 1));
    dustGeom.setAttribute('aPhase', new THREE.BufferAttribute(_dPha, 1));
    dustGeom.setAttribute('aBright', new THREE.BufferAttribute(_dBri, 1));
    var dustMat = new THREE.ShaderMaterial({
        uniforms: { uTime: { value: 0 }, uScale: { value: window.innerHeight * 0.5 } },
        vertexShader: spaceDustVS,
        fragmentShader: spaceDustFS,
        transparent: true,
        depthWrite: false,
        blending: THREE.AdditiveBlending,
        vertexColors: true
    });
    spaceDust = new THREE.Points(dustGeom, dustMat);
    scene.add(spaceDust);

    // WebGL ışık hızı — yıldızlar NOKTA olarak durur, hız arttıkça çizgiye uzar, çıkışta yeniden noktaya büzülür.
    // Model: kamera ekseni boyunca bir tünelde yıldızlar (açı, yarıçap, derinlik z). Ekran konumu = xy / z.
    // Çizgi = yıldızın z derinliğindeki izdüşümünden (kuyruk, sabit uç) z - uStretch derinliğindeki
    // izdüşümüne (baş, kenara doğru) uzanan parça. uStretch = 0 → nokta. uTime = tünelde kat edilen yol.
    {
        var WARP_COUNT = 2200;      // çizgi/yıldız sayısı
        var WARP_R_MIN = 0.02;      // tünel iç yarıçapı (merkezdeki boşluk)
        var WARP_R_MAX = 1.60;      // tünel dış yarıçapı (ekran yarı yüksekliği = 1)
        var baseGeom = new THREE.InstancedBufferGeometry();
        baseGeom.setAttribute('position', new THREE.BufferAttribute(new Float32Array([
            0.0,-0.5,0.0,  1.0,-0.5,0.0,  1.0,0.5,0.0,
            0.0,-0.5,0.0,  1.0,0.5,0.0,   0.0,0.5,0.0
        ]), 3));
        var iData = new Float32Array(WARP_COUNT * 4);
        for (var i = 0; i < WARP_COUNT; i++) {
            var _wr = Math.random();
            iData[i*4]   = Math.random() * Math.PI * 2;                                  // açı
            iData[i*4+1] = WARP_R_MIN + Math.pow(Math.random(), 0.7) * (WARP_R_MAX - WARP_R_MIN); // yarıçap
            iData[i*4+2] = Math.random();                                                // derinlik fazı
            iData[i*4+3] = 0.16 + 0.84 * _wr * _wr;                                      // parlaklık (çoğu soluk, azı parlak)
        }
        baseGeom.setAttribute('aInst', new THREE.InstancedBufferAttribute(iData, 4));

        var warpVS = [
            'attribute vec4 aInst;',
            'uniform float uSpeed;',     // 0..1 normalize hız (renk/kalınlık için)
            'uniform float uTime;',      // tünelde kat edilen yol (derinlik birimi, mod 1)
            'uniform float uStretch;',   // çizgi boyu (derinlik birimi); 0 = nokta
            'uniform float uAlpha;',     // genel görünürlük
            'uniform vec2 uRes;',
            'varying vec2 vUv;',
            'varying float vLen;',
            'varying float vA;',
            'varying float vTint;',
            'const float Z_NEAR = 0.06;',
            'const float Z_HEAD_MIN = 0.02;',
            '',
            'void main() {',
            '  float bright = aInst.w;',
            '  float aspect = uRes.x / uRes.y;',
            '  float z = Z_NEAR + fract(aInst.z - uTime) * (1.0 - Z_NEAR);',
            '  float near = 1.0 - z;',
            '  vec2 dir = vec2(cos(aInst.x), sin(aInst.x));',
            '  vec2 perp = vec2(-dir.y, dir.x);',
            '',
            '  // Kuyruk: yıldızın şimdiki yeri. Baş: aynı yıldız uStretch kadar yakındayken düşeceği yer (kenara doğru).',
            '  float zh = max(z - uStretch, Z_HEAD_MIN);',
            '  float pTail = aInst.y / z;',
            '  float pHead = aInst.y / zh;',
            '',
            '  // Kalınlık piksel cinsinden sabit: yakın yıldız biraz iri, hızda hafif kalınlaşır',
            '  float wPx = (2.2 + 2.6 * bright) * (0.7 + 0.9 * near * near) * (1.0 + 0.35 * uSpeed);',
            '  float hw = wPx / uRes.y;              // yarı kalınlık (ekran yarı yüksekliği = 1)',
            '  vLen = (pHead - pTail) / hw;          // çizgi boyu, yarı kalınlık biriminde',
            '  float a = mix(-1.0, vLen + 1.0, position.x);',
            '  float c = position.y * 2.0;',
            '  vec2 pos = dir * (pTail + a * hw) + perp * (c * hw);',
            '  pos.x /= aspect;',
            '',
            '  vUv = vec2(a, c);',
            '  vTint = fract(bright * 7.31 + aInst.z * 3.17);',
            '  // Uzakta belirir, kameranın hemen önünde söner (sarma sıçraması görünmez)',
            '  float fade = smoothstep(1.0, 0.86, z) * smoothstep(Z_NEAR, Z_NEAR + 0.06, z);',
            '  vA = bright * fade * uAlpha * (0.55 + 0.45 * near);',
            '  gl_Position = vec4(pos, 0.0, 1.0);',
            '}'
        ].join('\n');

        var warpFS = [
            'uniform float uSpeed;',
            'uniform float uGain;',
            'varying vec2 vUv;',
            'varying float vLen;',
            'varying float vA;',
            'varying float vTint;',
            '',
            'void main() {',
            '  // Kapsül: uçları yuvarlak çizgi; boy 0 iken yuvarlak nokta',
            '  float dx = vUv.x - clamp(vUv.x, 0.0, vLen);',
            '  float d = length(vec2(dx, vUv.y));',
            '  float core = exp(-d * d * 3.5) * (1.0 - smoothstep(0.75, 1.0, d));',
            '  float t = clamp(vUv.x / max(vLen, 0.001), 0.0, 1.0);   // 0 = kuyruk (merkez yanı), 1 = baş (kenar yanı)',
            '  float lenK = smoothstep(1.0, 14.0, vLen);               // 0 = nokta, 1 = belirgin çizgi',
            '  // Çizgi başta parlak, kuyruğa doğru söner; nokta iken tam parlak',
            '  float grad = mix(1.0, 0.40 + 0.60 * t, lenK);',
            '  vec3 restCol = mix(vec3(0.78, 0.87, 1.0), vec3(1.0, 0.94, 0.84), step(0.8, vTint));',
            '  vec3 lineCol = mix(vec3(0.46, 0.66, 1.0), vec3(0.96, 0.98, 1.0), sqrt(t));',
            '  vec3 col = mix(restCol, lineCol, lenK * (0.55 + 0.35 * uSpeed));',
            '  // Nokta ve çizgi parlaklığı ayrı çarpanla; toplamalı karışımda beyaza boğmayacak düzeyde',
            '  float a = vA * core * grad * mix(1.5, 1.8, lenK) * uGain;',
            '  gl_FragColor = vec4(col, a);',
            '}'
        ].join('\n');

        // Arka plan: SADECE çıkış flash — hyperspace boyunca karanlık kalır (Millennium Falcon referans)
        var bgGeom = new THREE.BufferGeometry();
        bgGeom.setAttribute('position', new THREE.BufferAttribute(new Float32Array([
            -1,-1,0, 1,-1,0, 1,1,0, -1,-1,0, 1,1,0, -1,1,0
        ]), 3));
        var bgVS = 'varying vec2 vP;void main(){vP=position.xy;gl_Position=vec4(position.xy,0.0,1.0);}';
        var bgFS = [
            'uniform float uAlpha;',
            'uniform float uFlash;',
            'varying vec2 vP;',
            'void main() {',
            '  float d = length(vP);',
            '  // Çıkış flash — kısa beyaz patlama, merkez en parlak',
            '  float flash = uFlash * exp(-d * d * 2.5);',
            '  vec3 col = vec3(0.95, 0.97, 1.0) * flash;',
            '  // Alpha: çok düşük taban + flash anında yüksek',
            '  gl_FragColor = vec4(col, max(uAlpha, flash * 0.85));',
            '}'
        ].join('\n');
        var bgMat = new THREE.ShaderMaterial({
            uniforms: { uAlpha: { value: 0.0 }, uFlash: { value: 0.0 } },
            vertexShader: bgVS, fragmentShader: bgFS,
            transparent: true, depthTest: false, depthWrite: false
        });
        warpBg = new THREE.Mesh(bgGeom, bgMat);
        warpBg.renderOrder = 9998;
        warpBg.frustumCulled = false;
        warpBg.visible = false;
        warpBg.layers.set(1);
        scene.add(warpBg);

        var warpMat = new THREE.ShaderMaterial({
            uniforms: {
                uSpeed: { value: 0.0 },
                uTime: { value: 0.0 },
                uStretch: { value: 0.0 },
                uAlpha: { value: 0.0 },
                uGain: { value: 1.0 },
                uRes: { value: new THREE.Vector2(window.innerWidth, window.innerHeight) }
            },
            vertexShader: warpVS, fragmentShader: warpFS,
            transparent: true, depthWrite: false, depthTest: false,
            blending: THREE.AdditiveBlending, side: THREE.DoubleSide
        });
        warpMesh = new THREE.Mesh(baseGeom, warpMat);
        warpMesh.frustumCulled = false;
        warpMesh.renderOrder = 9999;
        warpMesh.visible = false;
        warpMesh.layers.set(1);
        scene.add(warpMesh);
    }
    scene.add(camera);
    renderer.domElement.addEventListener('pointerdown', onPointerDown);
    renderer.domElement.addEventListener('click', onMouseClick);
    window.addEventListener('mousemove', onMouseMove);
    // Mobil touch desteği
    renderer.domElement.addEventListener('touchend', function(e) {
        if (e.changedTouches.length === 1) {
            var t = e.changedTouches[0];
            onMouseClick({ clientX: t.clientX, clientY: t.clientY, target: e.target, closest: function() { return null; } });
        }
    }, { passive: true });
    window.addEventListener('touchmove', function(e) {
        if (e.touches.length === 1) {
            var t = e.touches[0];
            onMouseMove({ clientX: t.clientX, clientY: t.clientY, target: e.target, closest: function() { return null; } });
        }
    }, { passive: true });
    animate();

    // --- PERFORMANS MODU OTOMATİK ALGILAMA ---
    if (perfMode === 'auto') {
        perfMode = detectWeakDevice() ? 'low' : 'high';
    }
    applyPerformanceMode();

    // --- OTOMATİK VERİ ÇEKME (GitHub Pages Desteği) ---
    fetchDataAutomatically();
};
