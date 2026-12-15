var _loadStart = Date.now();
var _besmelePlaying = false;
var _besmeleMinTime = 3000;
var _dataReady = false;
var _loadingDismissed = false;
var _autoplayBlocked = false;
var introWarp = false;
var introWarpTime = 0;

(function() {
    var a = document.getElementById('besmele-audio');
    if (!a) return;
    var setDur = () => {
        if (a.duration && isFinite(a.duration)) {
            _besmeleMinTime = Math.ceil(a.duration * 1000) + 800;
        }
    };
    a.addEventListener('loadedmetadata', setDur);
    if (a.readyState >= 1) setDur();
})();

var _dismissLoading = () => {
    var ls = document.getElementById('loading-screen');
    if (!ls || _loadingDismissed || ls.style.display === 'none') return;
    if (!_dataReady) return;
    if (_autoplayBlocked && !_besmelePlaying) return;
    // Besmele minimum süresini bekle (desktop+web)
    var elapsed = Date.now() - _loadStart;
    if (elapsed < _besmeleMinTime) {
        setTimeout(_dismissLoading, _besmeleMinTime - elapsed);
        return;
    }
    var audio = document.getElementById('besmele-audio');
    if (audio && _besmelePlaying && !audio.paused && !audio.ended) { setTimeout(_dismissLoading, 300); return; }   // duraklatılırsa 'ended' gelmez
    _loadingDismissed = true;
    fadeBesmeleAudio();
    _dropBesmeleUnlock();
    _retireBesmele();
    introWarp = true; introWarpTime = 0;
    ls.style.opacity = '0';
    setTimeout(() => { ls.style.display = 'none'; }, 1200);
};

// Besmele uygulama açılışında YALNIZ BİR KEZ okunur: çıkış/yenileme sonrası tekrar çalmaz.
var _besmeleDoneKey = 'kka_besmele_played';
var _besmeleAlreadyPlayed = () => { try { return sessionStorage.getItem(_besmeleDoneKey) === '1'; } catch(e) { return false; } };
var _markBesmelePlayed = () => { try { sessionStorage.setItem(_besmeleDoneKey, '1'); } catch(e) {} };
var _besmeleUnlock = null;
// Bir kez okunduktan sonra ses kaydı devreden çıkarılır: hiçbir yol (tarayıcı motoru, medya tuşu, dil değişimi) onu yeniden çalamaz
var _retireBesmele = () => {
    var a = document.getElementById('besmele-audio');
    if (!a || a.dataset.retired) return;
    if (!a.paused && !a.ended) { a.addEventListener('ended', _retireBesmele, { once: true }); return; }
    a.dataset.retired = '1';
    a.play = function () { return Promise.resolve(); };
    try { a.pause(); a.removeAttribute('src'); a.load(); } catch(e) {}
    _markBesmelePlayed();
};
// Açılış ekranı kapanınca bekleyen "dokununca çal" dinleyicisi kaldırılır (giriş ekranında geç çalmasın)
var _dropBesmeleUnlock = () => {
    if (!_besmeleUnlock) return;
    document.removeEventListener('click', _besmeleUnlock);
    document.removeEventListener('keydown', _besmeleUnlock);
    document.removeEventListener('touchstart', _besmeleUnlock);
    _besmeleUnlock = null;
};

var playBesmeleAudio = () => {
    if (_besmelePlaying) return;
    if (_besmeleAlreadyPlayed()) { _besmeleMinTime = 1200; _retireBesmele(); return; }

    // v2: masaüstünde de ses arayüzden çalınır (v1'deki Python winsound yok).
    var audio = document.getElementById('besmele-audio');
    if (!audio) return;
    audio.volume = 0.7;
    audio.addEventListener('ended', _dismissLoading, { once: true });
    audio.addEventListener('ended', _retireBesmele, { once: true });

    audio.play().then(() => {
        _besmelePlaying = true;
        _markBesmelePlayed();
    }).catch(() => {
        _autoplayBlocked = true;
        var hint = document.getElementById('loading-tap-hint');
        var spinner = document.getElementById('loading-spinner');
        var loadText = document.getElementById('loading-text');
        if (hint) hint.style.display = 'block';
        if (spinner) spinner.style.display = 'none';
        if (loadText) loadText.style.display = 'none';

        var unlock = _besmeleUnlock = () => {
            if (_besmelePlaying) return;
            if (hint) hint.style.display = 'none';
            if (spinner) spinner.style.display = 'block';
            if (loadText) loadText.style.display = 'block';
            audio.currentTime = 0;
            audio.play().then(() => {
                _besmelePlaying = true;
                _markBesmelePlayed();
                _dismissLoading();   // yoklamayı başlatır: ses duraklatılırsa açılış takılmasın
            }).catch(() => {
                _autoplayBlocked = false;
                _dismissLoading();
            });
            _dropBesmeleUnlock();
        };
        document.addEventListener('click', unlock);
        document.addEventListener('keydown', unlock);
        document.addEventListener('touchstart', unlock);
    });
};

var fadeBesmeleAudio = () => {
    _besmelePlaying = true;
    // Sunucuya bağlı (masaüstü/ağ) kullanımda Besmele kesilmez, doğal biter (v1 davranışı).
    if (isDesktopMode) return;
    var audio = document.getElementById('besmele-audio');
    if (!audio || audio.paused) return;
    var vol = audio.volume;
    var fade = setInterval(() => {
        vol -= 0.05;
        if (vol <= 0) { clearInterval(fade); audio.pause(); audio.currentTime = 0; _retireBesmele(); }
        else { audio.volume = vol; }
    }, 80);
};

var hideLoadingScreen = () => {
    _dataReady = true;
    _dismissLoading();
};

window.onload = async () => {
    isDesktopMode = await DatasetStore._checkServer();

    // Web modda sql.js ile DB'yi erken yukle (i18n + veri icin)
    if (!isDesktopMode && typeof WebDB !== 'undefined') {
        await WebDB.init();
    }

    await I18n.init();
    playBesmeleAudio();

    // Web modda veri yazma butonlarını devre dışı bırak
    if (!isDesktopMode) {
        _disableWebOnlyButtons();
    }

    var authValid = false;

    if (isDesktopMode && authToken) {
        try {
            var r = await fetch('/api/auth/me', { headers: { 'Authorization': 'Bearer ' + authToken } });
            if (r.ok) {
                var data = await r.json();
                authUser = data.username;
                authRole = data.role;
                currentUser = data.username;
                authValid = true;
                if (data.mustChangePassword) window._mustChangePw = true;
            }
        } catch(e) {}
        if (!authValid) {
            authToken = '';
            localStorage.removeItem('sgx_auth_token');
        }
    }

    if (isDesktopMode && !authValid) {
        // Giriş ekranı besmele bittikten sonra gelir (ses engelliyse dokunup dinlenmesi beklenir)
        var _loginShown = false;
        var _showLogin = () => {
            if (_loginShown) return;
            var elapsed = Date.now() - _loadStart;
            if (elapsed < _besmeleMinTime) { setTimeout(_showLogin, _besmeleMinTime - elapsed); return; }
            if (_autoplayBlocked && !_besmelePlaying) { setTimeout(_showLogin, 300); return; }
            var au = document.getElementById('besmele-audio');
            if (au && _besmelePlaying && !au.paused && !au.ended) {
                setTimeout(_showLogin, 300);   // bitince ya da duraklatılınca (medya tuşu) giriş gelir
                return;
            }
            _loginShown = true;
            _dropBesmeleUnlock();
            _retireBesmele();
            var ls = document.getElementById('loading-screen');
            ls.style.opacity = '0';
            setTimeout(() => {
                ls.style.display = 'none';
                document.getElementById('login-overlay').style.display = 'flex';
            }, 1200);
        };
        _showLogin();
    } else {
        if (isDesktopMode) {
            applyRoleUI();
            connectWS();
        }
        init();
        if (window._mustChangePw) setTimeout(function() { showForcePasswordChange(); }, 600);
    }
};

function _disableWebOnlyButtons() {
    var selectors = [
        document.getElementById('editor-btn-header')
    ];
    var tip = 'Lokal çalışma versiyonunda kullanılabilir';
    selectors.forEach(function(btn) {
        if (!btn) return;
        btn.classList.add('hdr-btn-web-disabled');
        btn.removeAttribute('onclick');
        btn.style.pointerEvents = 'none';
        var wrap = document.createElement('div');
        wrap.className = 'hdr-btn-web-disabled-wrap';
        wrap.style.display = 'inline-flex';
        btn.parentNode.insertBefore(wrap, btn);
        wrap.appendChild(btn);
        var tt = document.createElement('div');
        tt.className = 'web-disabled-tooltip';
        tt.textContent = tip;
        wrap.appendChild(tt);
    });
}
