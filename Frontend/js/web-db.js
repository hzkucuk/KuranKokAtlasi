/** Kur'an-ı Kerim Kök Atlası — Web Modu Veri Okuyucu (onceden uretilmis JSON dosyalari: data/*.json) */

var WebDB = {
    _db: null,
    _ready: false,
    _data: null,
    _roots: null,
    _locales: [],
    _localeMap: {},

    async _json(path) {
        var resp = await fetch(path);
        if (!resp.ok) throw new Error('fetch failed: ' + path + ' ' + resp.status);
        return resp.json();
    },

    async init() {
        if (this._ready) return this._db;
        try {
            var res = await Promise.all([
                this._json('data/data.json'),
                this._json('data/roots.json'),
                this._json('data/locales.json')
            ]);
            this._data = res[0];
            this._roots = res[1];
            this._locales = res[2];
            var self = this;
            await Promise.all(this._locales.map(function(m) {
                return self._json('data/locales/' + encodeURIComponent(m.lang) + '.json')
                    .then(function(l) { self._localeMap[m.lang] = l; })
                    .catch(function(e) { console.warn('WebDB locale failed:', m.lang, e); });
            }));
            this._db = this._data;
            this._ready = true;
            return this._db;
        } catch (e) {
            console.error('WebDB init failed:', e);
            return null;
        }
    },

    getFullData() {
        return this._data || { nodes: [] };
    },

    getFullRoots() {
        return this._roots || {};
    },

    getLocales() {
        return this._locales || [];
    },

    getLocale(langCode) {
        return this._localeMap[langCode] || {};
    }
};
