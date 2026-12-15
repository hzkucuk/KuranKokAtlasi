var onMouseMove = (event) => {
    if (event.target.closest('#tooltip')) return;
    var hTarget = event.target.closest('.ref-hover');
    if (hTarget) {
        var n = nodes.find(x => x.id === hTarget.dataset.id);
        if (n) {
            if (hTarget.closest('#hud-panel')) { showHudItemTooltip(n); }
            else { showTooltip(n, event.clientX, event.clientY); }
            return;
        }
    }
    var rect = renderer.domElement.getBoundingClientRect();
    mouse.x = ((event.clientX - rect.left) / rect.width) * 2 - 1;
    mouse.y = -((event.clientY - rect.top) / rect.height) * 2 + 1;
    raycaster.setFromCamera(mouse, camera);
    var intS = raycaster.intersectObjects(surahGroups, true);
    if (intS.length > 0) {
        var o = intS[0].object; while(o && !o.userData?.nodeData) o = o.parent;
        if(o) { showTooltip(o.userData.nodeData, event.clientX, event.clientY); return; }
    }
    if (ayahMesh) {
        var intA = raycaster.intersectObject(ayahMesh);
        if (intA.length > 0) { var n = ayahNodes[intA[0].instanceId]; if(n) { showTooltip(n, event.clientX, event.clientY); return; } }
    }
    // Önce neon tube'lara bak (görünen kalın çizgiler)
    if (highlightLines && highlightLines.length > 0) {
        var tubes = highlightLines.filter(m => m.userData.pair);
        var intT = raycaster.intersectObjects(tubes);
        if (intT.length > 0) {
            var pair = intT[0].object.userData.pair;
            if (pair) { showLineTooltip(pair, event.clientX, event.clientY); return; }
        }
    }
    // Neon yoksa arka plan çizgilerine bak
    if ((!highlightLines || highlightLines.length === 0) && lineSegments && lineNodePairs.length > 0) {
        raycaster.params.Line.threshold = 800;
        var intL = raycaster.intersectObject(lineSegments);
        if (intL.length > 0) {
            var segIdx = Math.floor(intL[0].index / 2);
            var pair = lineNodePairs[segIdx];
            if (pair) { showLineTooltip(pair, event.clientX, event.clientY); return; }
        }
    }
    scheduleHideTooltip();
};

// Sürükleme (kamerayı döndürme) bırakılınca tarayıcı bunu tıklama sayar: basılan yerden
// birkaç pikselden fazla kaymışsa tıklama değil sürüklemedir, yıldıza atlanmaz.
var _pointerDown = null;
var _DRAG_PX = 6;
var onPointerDown = (e) => { _pointerDown = { x: e.clientX, y: e.clientY }; };
var _wasDrag = (event) => {
    if (!_pointerDown) return false;
    var dx = event.clientX - _pointerDown.x, dy = event.clientY - _pointerDown.y;
    return dx * dx + dy * dy > _DRAG_PX * _DRAG_PX;
};

var _pickV = new THREE.Vector3();
var _PICK_SUN_PX = 16, _PICK_AYAH_PX = 9;
var _pickNodeOnScreen = (px, py, w, h) => {
    if (!nodes || !nodes.length) return null;
    var best = null, bestScore = 1;
    for (var i = 0; i < nodes.length; i++) {
        var n = nodes[i];
        _pickV.set(n.x, n.y, n.z).project(camera);
        if (_pickV.z < -1 || _pickV.z > 1) continue;            // kameranın arkasında / çok uzakta
        var dx = (_pickV.x * 0.5 + 0.5) * w - px;
        var dy = (-_pickV.y * 0.5 + 0.5) * h - py;
        var r = String(n.id).split(':')[1] === '1' ? _PICK_SUN_PX : _PICK_AYAH_PX;
        var score = Math.sqrt(dx * dx + dy * dy) / r;          // 1'in altı = pay içinde
        if (score < bestScore) { bestScore = score; best = n; }
    }
    return best;
};

var onMouseClick = (event) => {
    if (_wasDrag(event)) return;
    if (warpActive || event.target.closest('.hud-panel') || event.target.closest('.search-results') || event.target.closest('#tooltip')) return;
    var rect = renderer.domElement.getBoundingClientRect();
    mouse.x = ((event.clientX - rect.left) / rect.width) * 2 - 1;
    mouse.y = -((event.clientY - rect.top) / rect.height) * 2 + 1;
    raycaster.setFromCamera(mouse, camera);
    var intS = raycaster.intersectObjects(surahGroups, true);
    if (intS.length > 0) {
        var o = intS[0].object; while(o && !o.userData?.nodeData) o = o.parent;
        if(o && o.userData.nodeData) { warpTo(o.userData.nodeData); return; }
    }
    if (ayahMesh) {
        var intA = raycaster.intersectObject(ayahMesh);
        if (intA.length > 0) { var an = ayahNodes[intA[0].instanceId]; if (an) { hideTooltip(); warpTo(an); return; } }
    }
    // Önce neon tube'lara bak (ipucu kutusu hangi ışını gösteriyorsa tıklama da ona gider)
    if (highlightLines && highlightLines.length > 0) {
        var tubes = highlightLines.filter(m => m.userData.pair);
        var intT = raycaster.intersectObjects(tubes);
        if (intT.length > 0) {
            var pair = intT[0].object.userData.pair;
            if (pair) {
                var nd1 = nodes.find(nd => nd.id === pair.n1);
                var nd2 = nodes.find(nd => nd.id === pair.n2);
                if (nd1 && nd2) {
                    var d1 = camera.position.distanceToSquared(new THREE.Vector3(nd1.x, nd1.y, nd1.z));
                    var d2 = camera.position.distanceToSquared(new THREE.Vector3(nd2.x, nd2.y, nd2.z));
                    hideTooltip();
                    warpTo(d1 <= d2 ? nd2 : nd1);
                    return;
                }
            }
        }
    }
    // Uzak yıldızlar ekranda birkaç piksel: ekran uzayında en yakın yıldız seçilir (güneşlere daha geniş pay)
    var _sp = _pickNodeOnScreen(event.clientX - rect.left, event.clientY - rect.top, rect.width, rect.height);
    if (_sp) { hideTooltip(); warpTo(_sp); return; }
    // Neon yoksa arka plan çizgilerine bak
    if ((!highlightLines || highlightLines.length === 0) && lineSegments && lineNodePairs.length > 0) {
        raycaster.params.Line.threshold = 800;
        var intL = raycaster.intersectObject(lineSegments);
        if (intL.length > 0) {
            var segIdx = Math.floor(intL[0].index / 2);
            var pair = lineNodePairs[segIdx];
            if (pair) {
                var nd1 = nodes.find(nd => nd.id === pair.n1);
                var nd2 = nodes.find(nd => nd.id === pair.n2);
                if (nd1 && nd2) {
                    var d1 = camera.position.distanceToSquared(new THREE.Vector3(nd1.x, nd1.y, nd1.z));
                    var d2 = camera.position.distanceToSquared(new THREE.Vector3(nd2.x, nd2.y, nd2.z));
                    hideTooltip();
                    warpTo(d1 <= d2 ? nd2 : nd1);
                    return;
                }
            }
        }
    }
    var closestNode = null; var minDistance = 2500;
    nodes.forEach(n => {
        var nodePos = new THREE.Vector3(n.x, n.y, n.z);
        var distance = raycaster.ray.distanceToPoint(nodePos);
        if (distance < minDistance) { minDistance = distance; closestNode = n; }
    });
    if (closestNode) warpTo(closestNode);
};
