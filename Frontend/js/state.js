/** Kur'an-ı Kerim Kök Atlası — Paylaşılan Durum Değişkenleri */

// Uygulama versiyonu (tek kaynak: VERSION dosyası → build sırasında buraya yansır)
APP_VERSION = '2.0.0';

// Tohumlu rastgele sayi uretecleri (yerlesim konumlari yeniden yuklemede ayni kalsin)
var mulberry32 = (a) => () => {
    a |= 0; a = a + 0x6D2B79F5 | 0;
    var t = Math.imul(a ^ a >>> 15, 1 | a);
    t = t + Math.imul(t ^ t >>> 7, 61 | t) ^ t;
    return ((t ^ t >>> 14) >>> 0) / 4294967296;
};
var hashSeed = (str) => {
    var h = 2166136261;
    for (var i = 0; i < str.length; i++) { h ^= str.charCodeAt(i); h = Math.imul(h, 16777619); }
    return h >>> 0;
};
var makeLayoutRng = (name) => mulberry32(hashSeed('sgx-layout:' + name));

// Three.js sahne nesneleri
var scene, camera, renderer, composer, ayahMesh, lineSegments, controls, highlightLines, skyMesh;
var bloomPass = null;

// Performans modu
var perfMode = localStorage.getItem('sgx_perf') || 'auto';
var _labelFrame = 0;
var _labelTick = 0;

// İstatistik verileri
var sceneStats = {
    surahCount: 0, ayahCount: 0,
    uniqueRoots: 0, connectedRoots: 0,
    lineSegmentCount: 0, totalNodes: 0,
    layout: '', fps: 0
};

// Veri yapıları
var nodes = [];
var surahGroups = [];
var coronaMeshes = [];
var selCorona = null;
var ayahNodes = [];
var rootMap = new Map();
var labelSprites = [];
var lineNodePairs = [];
var originalData = null;
var currentLayout = 'spiral';   // varsayılan: düzenli Sarmal Gökada
var galaxyParticles = null;
var layoutMorph = null;
var rootDictionary = {};
var rootTranslations = {}; // Dil bazlı kök çevirileri { meaning, derived[].meaning }

// Etkileşim durumu
var raycaster = new THREE.Raycaster();
var mouse = new THREE.Vector2();
var currentAudio = null;
var audioCache = new Map();
var hoverTimeout = null;
var lastHoveredId = null;
var hudTooltipPinned = false;

// Warp durumu
var warpActive = false;
var warpProgress = 0;
var warpStart = new THREE.Vector3();
var warpEnd = new THREE.Vector3();
var warpTarget = new THREE.Vector3();
var warpMesh = null;
var warpBg = null;
var warpBlurPass = null;
var warpQuiet = false;
var warpPendingHud = null;   // ışık hızı bitince açılacak panel düğümü
var warpSpeed = 1;
var warpDrift = false;
var warpDriftTime = 0;
var warpDriftDir = new THREE.Vector3();
var warpPhase = 0;
var warpShakeX = 0;
var warpShakeY = 0;

// Cosmos atmosfer nesneleri
var nebulaMeshes = [];
var spaceDust = null;
var cosmicDustLanes = [];

// Ses durumu
var isAudioLoading = false;
var apiKey = null;

// Kimlik doğrulama durumu
var authToken = localStorage.getItem('sgx_auth_token') || '';
var authUser = '', authRole = '', isDesktopMode = false;
var currentUser = localStorage.getItem('sgx_username') || '';

// HUD durumu
var currentHudNode = null;
var activeSpeakBtn = null;

// Animasyon durumu
var _lastFrameTime = 0;

// Yükleme ekranı durumu
var _loadStart = Date.now();
var _besmelePlaying = false;
var _besmeleMinTime = 3000;
var _dataReady = false;
var _autoplayBlocked = false;
var introWarp = false;
var introWarpTime = 0;

// WebSocket durumu
var _ws = null, _wsReconnectTimer = null, _onlineUsers = [];

// Not sistemi durumu
var _notes = [];
var _activeNoteId = null;
var _noteSaveTimer = null;
