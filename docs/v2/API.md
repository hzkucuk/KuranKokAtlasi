# v1 HTTP/WS API porting spec (Python -> Rust/axum)

Source of truth: `DataEngine/desktop_app.py` (ProjeHandler, WebSocketServer), `db.py`, `db_schema.py`,
`sync_check.py`, `ai_parser.py`, `logger.py`. Line numbers refer to the v1.5.2 tree (branch `v2`, commit f5bd40d).
Goal: the unchanged `Frontend/` must keep working, so behaviour (status codes, JSON field names, Turkish
error strings, key order, side effects) is reproduced as listed here. Where v1 is buggy, the entry is marked
**[BUG]** and the decision is listed in section 5.

Route count: GET 29 + POST 18 + PUT 5 + DELETE 4 = **56 API routes** (PLAN.md says 57; the extra one is the
implicit static-file GET fallback). Everything else is static serving.

---------------------------------------------------------------------------------------------------

## 0. Cross-cutting behaviour

### 0.1 Transport
- `http.server` ThreadingMixIn, protocol HTTP/1.0 (one request per connection, `Connection: close` semantics),
  socket timeout 30 s. Rust may use HTTP/1.1 keep-alive; the frontend does not care.
- Config (`config.json` > env `SGX_PORT`/`SGX_HOST` > CLI `--port/--host/--mode`), defaults in code:
  `port 8080, host "127.0.0.1", auto_port true, mode "server", server_ip "127.0.0.1", server_port 8080,
  server_ws_port 8081`; optional `ws_port` (default PORT+1), `allowed_hosts` (list of str, default []).
  The shipped `DataEngine/config.json` sets `auto_port:false, ws_port:8081, allowed_hosts:[]`.
  `auto_port:true` => HTTP tries PORT..PORT+19 (first free), WS port = first free from (actual PORT)+1.
  `PORT`/`WS_PORT` are the *bound* values and are what `/api/info` reports.

### 0.2 Headers on EVERY response (incl. static, 204, errors)
`Cache-Control: no-store, must-revalidate`, `Expires: 0`, `X-Content-Type-Options: nosniff`.
No CORS headers at all. `OPTIONS <anything>` -> `204`, empty body, only those headers (no Content-Length).

### 0.3 `_json_response(data, code=200)` (desktop_app.py:983)
- Body = `json.dumps(data, ensure_ascii=False, separators=(',',':'))` UTF-8 (compact, raw non-ASCII).
- `Content-Type: application/json; charset=utf-8`; `Content-Length` of the final bytes.
- If `len(body) > 32*1024` (32768, uncompressed bytes, strictly greater) AND `Accept-Encoding` header
  lowercased contains substring `gzip` -> gzip level 5, add `Content-Encoding: gzip` and `Vary: Accept-Encoding`.
  No `Vary` when not compressed. (No q-value parsing; `gzip;q=0` still compresses.)
- After a 413 was sent on the same request, any further `_json_response` with code != 413 is suppressed.
- `/api/download/*` is the only non-JSON API response (raw bytes, never gzipped).
- Key order of every dict below = Python insertion order = order in this document. serde_json needs
  `preserve_order`; use ordered structs/`IndexMap` where shapes are fixed.

### 0.4 `_read_body()` (desktop_app.py:962)
- `Content-Length` header: parse int; ValueError -> body `None`. `0`, missing, negative -> `None`.
- `> 64*1024*1024` (67108864) -> reply `413 {"error":"İstek çok büyük"}` immediately, close connection, body
  not read; handler then returns `None` and the handler's own 400 is suppressed (see 0.3).
- Else `json.loads(raw)`; any exception (bad JSON, bad UTF-8, empty) -> `None`. No chunked-transfer support
  (no Content-Length => None). Python accepts `NaN`/`Infinity`, any top-level JSON type.
- Handlers mostly do `if not body:` -> **`{}` and `[]` count as missing** -> 400. Exceptions to this:
  `_save_notes` (`body is None` only, so `[]`/`{}` are valid and saved), `_save_dataset`/`_save_locale`
  (`is None` only), `_sync_notify`/`_update_user_role` (`None` tolerated, see entries).
- v1 crashes (connection dropped, no reply) when a handler calls `.get` on a non-dict JSON (e.g. login with
  `"abc"` or `[1]`, `username` not a string, dataset body a list). Rust: reply 400 `{"error":"Geçersiz istek"}`
  (same text the handler uses for a missing body); nothing depends on the crash.

### 0.5 Routing quirks (important)
- Dispatch for **GET** uses `urlparse(self.path).path` (no query). Dispatch for **POST/PUT/DELETE** uses the raw
  `self.path` **including `?query`** with exact `==` for fixed paths: `POST /api/auth/login?x=1` -> `404
  {"error":"Bulunamadi"}`. Prefix routes (`startswith`) still match.
- Path parameters are sliced from the **raw** `self.path` (query string leaks into the param) for: GET
  `/api/locale/*`, `/api/dataset/*`, `/api/db/root-translations/*`, `/api/db/locale/*`, `/api/db/root/*` and all
  PUT/DELETE param routes. GET `/api/download/*` is the exception (uses the parsed path). Rust: slice from the
  raw request-target to stay identical (a `?x` suffix then makes `_safe_name` fail -> 400); harmless to deviate.
- Param decoding = `urllib.parse.unquote` (percent-decoding only, `+` stays `+`, invalid UTF-8 -> U+FFFD).
  Query values (`parse_qs`) use form decoding (`+` -> space) and **drop blank values** (`?search=` behaves as
  absent -> default). Only the first value of repeated keys is used.
- Exact-match fixed paths: no trailing-slash tolerance (`/api/datasets/` is not the list route).
- Fallthrough: unmatched GET (including unknown `/api/...`) goes to the static handler (0.7): **HTML 404**, not
  JSON. Unmatched POST/PUT/DELETE -> JSON `404 {"error":"Bulunamadi"}`. HEAD -> static handler only.
- GET order matters: exact `/api/datasets`, `/api/locales`, `/api/db/locales`, `/api/db/roots-list`,
  `/api/db/roots-dict` are tested before the prefix routes `/api/dataset/`, `/api/locale/`, `/api/db/locale/`,
  `/api/db/root/`. PUT: `/api/db/verse/*/roots` (endswith `/roots`) before `/api/db/verse/*`.
- Unhandled exception inside a handler = socket closed, no response. Handlers wrap DB work in
  `except Exception as e: {"error": str(e)}, 500`; those messages are Python/sqlite text and cannot be
  byte-identical (Rust: use the error's Display; frontend only shows them in alerts).
- `int()` conversions of query params sit inside `try` for `/api/db/*` (-> 500 with Python text
  `invalid literal for int() with base 10: 'x'`) but **outside** any `try` in `/api/logs` (-> dropped
  connection). Rust: 400 or 500 both acceptable; keep 500 for db routes.

### 0.6 Host allow-list (`parse_request`, desktop_app.py:855) -> 421
Applied to every HTTP request (not to the WS port). Missing `Host` -> reject. Else lowercase+strip; if it starts
with `[` take through the first `]` (inclusive); else `rsplit(':',1)[0]`. Allowed set (lowercased):
`127.0.0.1, localhost, [::1], SERVER_IP, get_local_ip(), socket.gethostname(), gethostname()+".local"`,
plus `HOST` if not in (`0.0.0.0`, `::`, ``), plus `config.allowed_hosts` (strings, stripped, lowercased).
Rejected -> `send_error(421,'Misdirected Request')` = HTML error page (not JSON), connection closed. Log
warning `Gecersiz Host basligi reddedildi`. `get_local_ip()` = local address of a UDP socket "connected" to
8.8.8.8:80 (no packet sent), fallback `127.0.0.1`, cached 60 s. (A Host without port and with a raw IPv6
address is not handled specially; irrelevant.)

### 0.7 Static files (everything not an API route)
- Web root = `<BASE_DIR>/Frontend` (`ROOT_DIR`). Dev: repo root `Frontend/`; frozen: next to the bundle.
- `SimpleHTTPRequestHandler`: `/` and any directory with `index.html` serve it (200, no redirect); directory
  without trailing slash -> 301 to `path/`; directory without index -> auto-generated HTML listing (do not
  port; 404 is fine). `..` components are stripped; query/fragment dropped; `%xx` decoded.
- **No path restrictions, no auth**: everything under `Frontend/` is public, including `Frontend/data/*.json`
  (web-mode data, needed by the sql.js/WebDB fallback), `Frontend/datasets/*.json`, `Frontend/locales/*`,
  `Frontend/locales/.last_lang`. `.woff2` forced to `font/woff2`; other types from `mimetypes`. `Last-Modified`
  + `If-Modified-Since` -> 304; no Range support (always 200 full body) - serving 206 is harmless.
- Missing file / unknown `/api/*` GET -> `404` HTML page (`send_error`, message "File not found"). Frontend never
  parses it.
- The window opens `/index.html`. Static writes happen only via `/api/locale/*` POST and `/api/db/export`
  (they write into `Frontend/`; in an installed build that dir may be read-only -> 500).

### 0.8 Sessions (`_sessions`, in memory only; lost on restart)
- Token: `secrets.token_hex(32)` (64 hex chars). Sent as `Authorization: Bearer <token>` (exact case,
  `startswith('Bearer ')`, token = `header[7:]`). Header name is `Authorization`; no cookie. WS and
  `/api/download` also accept `?token=`.
- Session dict: `{username, role, real_role, must_change, last_seen}`. `role` is the *effective* role:
  `'viewer'` while `must_change`, else the user's stored role. `real_role` is stored but never read by any check.
- TTL: `SESSION_TTL = 12*3600` s of inactivity. `_lookup_session` refreshes `last_seen = now` on **every**
  successful lookup (sliding), expired -> deleted, treated as no session. Additional sweep of expired sessions
  runs inside `_login_blocked` (each login attempt).
- Logout deletes only the presented token. Deleting a user deletes all that user's tokens. Changing password
  deletes the user's *other* tokens. Role change updates live sessions of that user (`real_role`, and `role`
  = viewer if `must_change` else new role).
- A live WS connection is **not** closed when its token is logged out/expired (no re-check).

### 0.9 Roles
`admin` > `editor` > `viewer` (stored per user in `users.json`). Effective role is `session['role']`.
- viewer: read-only (writes -> 403 with the per-endpoint text below).
- editor: dataset save/delete/rename/duplicate, locale file save, verse meal/dipnot/tefsir edit
  (`PUT /api/db/verse/*`).
- admin: users, roots, DB admin/export/changelog/integrity, logs, sync, overrides, `PUT /api/db/locale/*`.
- `must_change` accounts (default password `admin123` still set, or `must_change:true` flag) are viewer until
  the password is changed, and (a) cannot log in from a non-loopback address, (b) cannot change the password
  from a non-loopback address. Loopback = `127.0.0.1`, `::1`, `::ffff:127.0.0.1` (socket peer address; no
  `X-Forwarded-For`).

Two guard shorthands used below:
- **G401** = no valid session -> `401 {"error":"Yetkisiz"}`.
- **G403** = no valid session OR role not allowed -> `403 {"error":"Yetkisiz"}` (note: 403, not 401, even with no
  session at all).

### 0.10 Login rate limiting
In-memory `_login_fails: {(ip, username.lower()): [timestamps]}`. Window 15 min. Before verifying credentials:
purge expired entries; blocked if failures for `(ip, username.lower())` >= 5 **or** total failures for the ip
>= 20 -> `429 {"error":"Çok fazla hatalı deneme. Biraz sonra tekrar deneyin."}` (applies even to a correct
password). A failed attempt (unknown user or wrong password) appends `now` for that key. Success clears that
key only. Concurrency cap: a `BoundedSemaphore(4)` around the scrypt verify. Unknown users are verified
against a dummy hash so timing matches. Username used for the key is the stripped body value (not canonical).

### 0.11 Password hashing
`hashlib.scrypt(pw.utf8, salt=salt.utf8, n=16384, r=8, p=1, dklen=32)`, **salt is the 32-char hex string used
as its UTF-8 bytes (not hex-decoded)**. Stored `password = "scrypt$16384$8$1$<64 hex>"`, `salt = token_hex(16)`.
Verify parses n/r/p/dklen from the stored string, `hmac.compare_digest`. Legacy hash (no `scrypt$` prefix):
`sha256((salt+pw).utf8).hexdigest()`; on successful login a legacy hash is re-hashed to scrypt and the file
saved. Default admin password constant `admin123`.

---------------------------------------------------------------------------------------------------

## 1. Data files & formats

Data dir `USER_DATA_DIR`: dev = `DataEngine/`; frozen = `%APPDATA%/KuranKokAtlasi` (`app_paths.appdata_dir()`;
a legacy `%APPDATA%/SemantikGalaksi` dir is renamed to it on first use, fallback to the old one if the rename
fails). Frozen first-run migration (`_migrate_old_data`) copies from the exe dir **only files missing at the
destination**: `notes/`, `webview_data/`, `Frontend/datasets/` -> `datasets/`, `config.json`, `quran.db`.

| Path | Format / notes |
|---|---|
| `quran.db` (+ `-wal`, `-shm`) | SQLite, WAL, `foreign_keys=ON` on every connection, `busy_timeout=10000`. Schema in `db_schema.py` (below). Dev path `DataEngine/quran.db`. |
| `webview_data/users.json` | JSON array, `indent=2`, `ensure_ascii=False`, written via `users.json.tmp` + `os.replace`, mode 0600. Item: `{"username","password","salt","role","must_change"?}`. `must_change` only present (true) on the auto-created admin; removed on password change. **Re-read from disk on every call, no cache.** Missing file -> auto-create `[{"username":"admin","password":scrypt("admin123"),"salt":..,"role":"admin","must_change":true}]`. Unparseable file -> treated as `[]` (nobody can log in). No lock around read-modify-write. |
| `webview_data/.api_keys` | `base64(utf8(json.dumps([{ "key", "status" }])))`, mode 0600. Only used by the desktop shell (`_sync_env_key_to_stores`, from `DataEngine/.env` `API_KEY=`); **no HTTP endpoint reads/writes it**. Keep file format but low priority. |
| `config.json` | keys in 0.1. Read-only for the server. |
| `notes/<username>.json` | opaque JSON (frontend: array of note objects with at least `id` (string), `title`, `updated`). Written `indent=2, ensure_ascii=False`. Dir created lazily. |
| `datasets/<name>.json` | `{ "nodes":[...], ..., "_meta": { "modifiedBy", "modifiedAt", "_history":[...] } }`, written `indent=2, ensure_ascii=False`. Listing sorted by `sorted(os.listdir)` (codepoint order). `PROTECTED_DATASETS` and `PROTECTED_LOCALES` are **empty sets** (all protection branches are dead code; keep the checks optional). |
| `logs/{system,auth,crud}.log` | line format `%(asctime)s | %(name)s | %(levelname)-7s | %(message)s`, date `%Y-%m-%d %H:%M:%S`, message = `text | k=v k=v`. Rotating 5 MB x 5. `/api/logs` parses it with `split(' | ', 3)`; a Rust logger must keep this format if the endpoint is to read it. Dev dir `DataEngine/logs`. |
| `backups/quran_backup_YYYYmmdd_HHMMSS.db` | next to `quran.db` (`dirname(DB_PATH)/backups`). |
| `site_config.json` | AI parser hints (read-only in practice; `_save_site_config` never called). Not needed. |
| `Frontend/locales/` | **No UI locale JSON ships any more** (only `besmele_*.wav`). UI locales live in the DB (`ui_translations`, `locale_meta`). The file-based `/api/locale*` routes are legacy and unused by the frontend. `Frontend/locales/.last_lang` is written by the desktop bridge (`save_lang_pref`, regex `^[A-Za-z]{2}-[A-Za-z]{2}$`), not by HTTP. |

### 1.1 `quran.db` tables (full DDL in `db_schema.py` `SCHEMA_SQL`, copy it verbatim into the Rust migration)
`verses(id TEXT PK "s:a", sure_no, ayet_no, ayet, meal, dipnot, dipnot_parsed, mapping_data, tefsir_popup,
local_overrides, audio, surah)`; `roots(root PK, meaning_tr, meaning_ar, pronunciation, CHECK length(root)>=2)`;
`verse_roots(verse_id, root, position, PK(verse_id,root), FK cascade)`; `derived_words(id AUTOINCREMENT, root,
word, meaning_tr)`; `root_translations(root, lang, meaning)`; `derived_translations(derived_id, lang, meaning)`;
`change_log(id, table_name, record_id, action CHECK IN ('INSERT','UPDATE','DELETE'), field_name, old_value,
new_value, changed_by DEFAULT 'system', changed_at DEFAULT datetime('now','localtime'))`;
`ui_translations(lang, key, value)`; `locale_meta(lang PK, name, native_name, flag, direction, besmele_audio)`.
Triggers (must be created; they write change_log with `changed_by='system'`): `trg_roots_insert`,
`trg_roots_update` (WHEN `OLD.meaning_tr != NEW.meaning_tr OR OLD.meaning_ar != NEW.meaning_ar`),
`trg_roots_delete`, `trg_verse_roots_insert`, `trg_verse_roots_delete`. No trigger on `verses`.
Startup migration (`init_db`): add `verses.local_overrides` if missing; `INSERT OR IGNORE` seeds for
`auth.mustChangePassword` (EN/ES/IT/RU); `UPDATE ui_translations` renames (`UI_TRANSLATION_RENAMES`) only when
the stored value equals the old default. Copy these two dicts verbatim.

Which endpoint groups touch which tables:
- verses/roots editor (`/api/db/verses|roots-list|translations|verse|root`): `verses, roots, verse_roots,
  derived_words, root_translations, change_log`.
- 3D data (`/api/db/data`, `/api/db/roots-dict`): `verses, verse_roots, roots, derived_words`.
- i18n (`/api/db/locales|locale|root-translations`, `POST /api/locale/roots_*`): `locale_meta, ui_translations,
  root_translations, derived_words, derived_translations, roots`.
- audit/stats/integrity/changelog: all tables, `change_log`.
- sync (`/api/sync/*`): `verses` (read+update); backup: whole DB.
- everything else (auth, notes, datasets, logs, info, online-users): no DB, files/memory only.

---------------------------------------------------------------------------------------------------

## 2. Endpoint reference

Format per entry: auth - input - success - errors - side effects - caller. "Caller" = `Frontend/js` file:line
(grep of `/api/`); "none" = no frontend caller (admin/legacy API still to be ported for parity).
Role strings for errors are verbatim v1 text; mind the accent differences (`Geçersiz` vs `Gecersiz`).

### 2.1 Auth

**E01 POST /api/auth/login** - auth none (rate-limited, 0.10). Caller: auth.js:24.
- Body `{username:str, password:str}`; `username` is stripped, `password` not. Missing/empty/falsy body ->
  `400 {"error":"Geçersiz istek"}`.
- Order: rate-limit check (429) -> lookup user case-insensitively (`username.lower()`) -> scrypt verify (dummy
  when unknown) -> fail: `401 {"error":"Kullanıcı adı ya da şifre hatalı"}` (same text for unknown user / bad
  password) -> success: canonical `username` from the file; clear fail counter; if `must_change` and peer not
  loopback -> `403 {"error":"Bu hesabın şifresi henüz değiştirilmedi. İlk girişi sunucu bilgisayarında yapın."}`;
  legacy hash upgraded+saved; session created.
- 200 `{"token":"<64hex>","username":"<canonical>","role":"<effective>","mustChangePassword":bool}`.
  `role` is `viewer` when `mustChangePassword`.
- `_must_change_password(user)` = `user.must_change` truthy OR default password still verifies (second scrypt).
- Side effects: `users.json` rewritten only on legacy-hash upgrade; in-memory session; auth.log.

**E02 POST /api/auth/logout** - auth none. Caller: auth.js:59. No body needed. Removes the Bearer token if
present. Always `200 {"ok":true}` (also with no/invalid token).

**E03 GET /api/auth/me** - G401. Callers: auth.js:152, loading.js:126.
200 `{"username":..,"role":<effective>,"mustChangePassword":bool}`. 401 `{"error":"Yetkisiz"}`.
Refreshes `last_seen`.

**E04 GET /api/auth/users** - admin, **G403**. Caller: auth.js:74.
200 JSON array in file order `[{"username":"admin","role":"admin"}, ...]` (no hashes, no `must_change`).

**E05 POST /api/auth/users** - admin, G403. Caller: auth.js:107.
Body `{username, password, role?}`; falsy body -> `400 "Geçersiz istek"`. `username`/`password` are
`.strip()`ped (passwords with edge spaces are stored stripped; login does not strip -> cannot log in; keep
quirk or document). `role` default `viewer`; any value not in (admin, editor, viewer) silently becomes `viewer`.
Validation order: empty username/password -> `400 "Kullanıcı adı ve şifre gerekli"`; username invalid
(`_safe_name(username, ext=None)` fails, or `len>40`, or ends with `.`) -> `400 "Kullanıcı adı yalnız harf,
rakam, - _ . içerebilir"` (message is narrower than the rule: spaces and `()` are also accepted by
`_safe_name`); `len(password)<8` -> `400 "Şifre en az 8 karakter olmalı"`; duplicate case-insensitive ->
`409 "Bu kullanıcı zaten var"`.
200 (not 201) `{"ok":true,"username":"<as typed>","role":"<role>"}`. Writes `users.json` (appends
`{username,password,salt,role}`, no `must_change`). auth.log. No WS.

**E06 PUT /api/auth/user/{username}** - admin, G403. Caller: auth.js:129.
`username` = unquote of the raw path remainder; **exact (case-sensitive) match**. Body `{role}`; missing/invalid
body is *not* an error: role becomes `viewer`; role not in the 3 values -> `viewer`. (Missing body therefore
**demotes the user to viewer**.) If the body was oversize (413 already sent) return without more output.
200 `{"ok":true}` even if the user does not exist (no 404). Admin may demote themself. Writes `users.json`;
updates live sessions (0.8).

**E07 DELETE /api/auth/user/{username}** - admin, G403. Caller: auth.js:124.
`username == session.username` (exact) -> `400 "Kendinizi silemezsiniz"`. Else removes all entries with that
exact username (no-op if none) -> `200 {"ok":true}`. Last-admin is not protected. Deletes that user's sessions.
Notes file of the user is left in place.

**E08 POST /api/auth/change-password** - G401. Caller: auth.js:141.
Body `{oldPassword, newPassword}` (not stripped). Checks in order: falsy body -> `400 "Geçersiz istek"`; empty
`newPassword` -> `400 "Yeni şifre gerekli"`; user (exact session username) missing -> `404 "Kullanıcı
bulunamadı"`; wrong old -> `401 "Mevcut şifre hatalı"`; session `must_change` and peer not loopback ->
`403 "Varsayılan şifre yalnız sunucu bilgisayarında değiştirilebilir"`; `len(new)<8` or `new == "admin123"` ->
`400 "Yeni şifre en az 8 karakter olmalı ve varsayılan şifre olamaz"`.
200 `{"ok":true}`. Effects: new salt+scrypt, `must_change` key removed, `users.json` saved; all *other* sessions of
the user removed; current session -> `must_change=false, role=real_role=stored role`.

### 2.2 Notes (per-user file `notes/<username>.json`, path via `_safe_join`)

**E09 GET /api/notes** - G401. Caller: notes.js:11. 200 = file content (any JSON, normally array) or `[]` when
the file is missing/unreadable. `_safe_join` failure (impossible for valid usernames, possible for legacy
names) -> `400 "Gecersiz kullanici"` (unaccented).

**E10 POST /api/notes** - G401. Caller: notes.js:24. Body = the whole notes JSON (any type; `None` only when
missing/invalid/zero-length -> `400 "Geçersiz veri"`; `[]` is valid). Writes file (`indent=2`). 200 `{"ok":true}`.
IO error -> `500 {"error":"<text>"}`. `400 "Gecersiz kullanici"` as above. crud.log.

**E11 DELETE /api/note/{id}** - G401. Caller: notes.js:71. `id` = unquote(raw remainder). Loads file, removes
items whose `n.get('id') != id` filter, rewrites. Missing file -> `200 {"ok":true}`. 200 `{"ok":true}`; IO/parse
error -> `500 {"error":...}`; `400 "Gecersiz kullanici"`. (Items are compared as given: an `id` that is a number
never matches the string param.)

### 2.3 Datasets (files in `datasets/`)

`_safe_name(name, ext='.json')` rules (used for every filename param and for usernames with `ext=None`):
non-str -> invalid; `unicodedata.normalize('NFC', name.strip())`; invalid if empty, `len>200`, starts with `.`,
contains `/`, `\`, NUL or `..`, `ext` given and `not name.lower().endswith(ext)`, any char that is not
`str.isalnum()` and not in `- _ . ( )` (note: **space is allowed**), or `name.split('.')[0].upper()` is one of
`CON PRN AUX NUL COM1-9 LPT1-9`. `_safe_join(base, name, ext)`: normalized name, `realpath(base/name)` must have
`dirname == realpath(base)`; else None. **The file is created/read under the NFC-normalized, stripped name, but
success responses echo the raw (unquoted, unnormalized) `name`.** `str.isalnum()` = Unicode categories L*, Nd,
and anything with a numeric value (No, Nl, CJK numerals); Rust `char::is_alphanumeric` also admits combining
marks flagged Other_Alphabetic (e.g. Arabic harakat) that Python rejects - implement with general categories.

**E12 GET /api/datasets** - G401. Callers: data-store.js:64. 200 array sorted by filename:
`[{"name":"x.json","nodeCount":int,"modified":float(st_mtime secs),"date":"%d.%m.%Y %H:%M" (local),
"modifiedBy":str ("" if none),"sizeKB":float round(bytes/1024,1)}]`. Only `*.json` files; each file is fully
parsed; a file that fails to parse or is not an object is **silently omitted**. `nodeCount = len(data.nodes)`
(0 if absent). Dir auto-created. `round(...,1)` semantics: see 4.2.

**E13 GET /api/dataset/{name}** - G401. Caller: data-store.js:51. Order: session; `_safe_join(DATASETS_DIR,name)`
None -> `400 "Gecersiz dosya adi"`; missing -> `404 "Bulunamadi"`; 200 = re-serialised file (compact, may gzip).

**E14 POST /api/dataset/{name}** - G401; viewer -> `403 "Düzenleme yetkiniz yok"`; editor/admin. Caller:
data-store.js:35 (response not inspected). Order: session, role, body `None` -> `400 "Geçersiz JSON"` (accented),
path invalid -> `400 "Gecersiz dosya adi"`.
Body = full dataset object (non-object -> v1 crashes; Rust 400). Server rewrites `_meta`:
- `_meta` created if absent; `_meta._history` created if absent.
- `history_entry = {"user":<session user>,"timestamp":"%Y-%m-%dT%H:%M:%S" (server local, no tz),
  "action":"update"|"create"}`; when the target file already exists and parses: `action="update"` plus
  `"before":{"nodeCount":len(old.nodes),"keyCount":len(old top-level keys),"sizeBytes":old file size}` and
  `"after":{"nodeCount":len(new.nodes),"keyCount":len(new top-level keys)}` (key count of the new body
  *after* `_meta` was added). Existing file that fails to parse counts as "create".
- `_history.insert(0, entry)`, truncated to 50 (`MAX_HISTORY_ENTRIES`).
- `_meta.modifiedBy = session user`, `_meta.modifiedAt = same timestamp format` (overrides client values).
Writes file `indent=2, ensure_ascii=False`. 200 `{"ok":true,"name":"<raw name>"}`.
**WS broadcast after the response**: `{"type":"dataset_saved","name":<raw name>,"username":<user>}`.
crud.log `Dataset kaydedildi`.

**E15 DELETE /api/dataset/{name}** - G401; viewer -> `403 "Silme yetkiniz yok"`. Caller: data-store.js:79.
`400 "Gecersiz dosya adi"` for bad name. Missing file is **not** an error. 200 `{"ok":true}`. WS broadcast
`{"type":"dataset_deleted","name":<raw>,"username":<user>}` (sent even if nothing was deleted).

**E16 POST /api/dataset-rename** - `session` missing or viewer -> **403 "Yetkisiz"** (not 401). Caller: none.
Body `{oldName,newName}`; falsy body -> `400 "Geçersiz istek"`; either empty -> `400 "İsim gerekli"`;
`.json` appended to `newName` if absent (case-sensitive `endswith('.json')`: `X.JSON` gets `.json` appended);
invalid either -> `400 "Gecersiz dosya adi"`; source missing -> `404 "Kaynak bulunamadı"`; target exists ->
`409 "Bu isimde dosya zaten var"`. 200 `{"ok":true,"name":"<newName with .json>"}`. `os.rename`.
WS `{"type":"dataset_renamed","oldName":..,"newName":..,"username":..}`. (Protected-name checks first, dead.)

**E17 POST /api/dataset-duplicate** - same guard as E16. Caller: none. Body `{sourceName,newName}`; falsy ->
`400 "Geçersiz istek"`; empty -> `400 "İsim gerekli"`; `400 "Gecersiz dosya adi"`; `404 "Kaynak bulunamadı"`;
`409 "Bu isimde dosya zaten var"`. 200 `{"ok":true,"name":<newName with .json>}`; `shutil.copy2` (keeps mtime).
WS `{"type":"dataset_duplicated","sourceName":..,"newName":..,"username":..}`.

**E18 GET /api/download/{name}** - session via `?token=` (if the param is present it is used *instead of* the
header) else `Authorization`. No session -> `401 "Yetkisiz"`. Caller: none. Name from the parsed path,
unquoted; `400 "Gecersiz dosya adi"`; `404 {"error":"Bulunamadı"}` (accented, differs from E13). 200 raw bytes,
`Content-Type: application/octet-stream`, `Content-Disposition: attachment; filename="<raw name>"`,
`Content-Length`. v1 fails for names with non-Latin-1 characters (header encoding error -> dropped connection);
Rust may use RFC 5987 `filename*`.

### 2.4 Locale files (legacy, `Frontend/locales/`)

**E19 GET /api/locales** - G401. Caller: none. Array sorted by name of `*.json` not starting with `roots_`:
`[{"name","sizeKB":float,"date":"%d.%m.%Y %H:%M"}]` (currently `[]`: dir has no JSON).

**E20 GET /api/locale/{name}** - G401. Caller: none. `400 "Gecersiz dosya adi"`, `404 "Bulunamadi"`, 200 file JSON.

**E21 POST /api/locale/{name}** - G401; viewer -> `403 "Duzenleme yetkiniz yok"` (unaccented; editors allowed).
Caller: none. Name `_safe_name` fail -> `400 "Gecersiz dosya adi"`; body `None` -> `400 "Gecersiz JSON"`.
- If `name` starts with `roots_` and ends `.json`: `lang = name.replace('roots_','').replace('.json','')` (naive
  replace-all) -> `db.save_root_translations(lang, body, user)`; 200 `{"ok":true,"name":name,"added":n,"updated":n}`;
  failure `500 {"error":..}`. Body shape `{ "<root>": {"meaning":str, "derived":[{"word","meaning"}]}, "_meta"? }`.
- Else writes `Frontend/locales/<name>` (`indent=2`); 200 `{"ok":true,"name":name}`.

### 2.5 Roots bulk

**E22 POST /api/roots** - G401 (no session -> **401**); not admin -> `403 {"error":"Kok sozlugu sadece admin
tarafindan duzenlenebilir"}`. Caller: none. Body must be an object (`None`/non-dict -> `400 "Gecersiz JSON"`).
`db.save_roots_bulk(body, user)` -> 200 `{"ok":true,"added":n,"updated":n,"removed":n}`; exception -> 500.
Effects (single transaction in Rust!): for each key != `_meta`: upsert `roots(meaning_tr<-.meaning,
meaning_ar<-.meaning_ar, pronunciation<-.pronunciation)`, **delete all `derived_words` of the root then
re-insert from `.derived[]{word,meaning}`** (new AUTOINCREMENT ids; `derived_translations` rows cascade-deleted);
roots not in the payload (and not `_meta`) are deleted incl. their `verse_roots` (FK cascades remove
translations/derived); one `change_log` row `('roots','bulk','UPDATE','count',"added=A,updated=U,removed=R",user)`
plus trigger rows. No WS.

### 2.6 Server info / presence / logs

**E23 GET /api/info** - **G401** (since 4b773d1). Callers: data-store.js:8, settings.js:88 - both use plain
`fetch` **without** `Authorization`. 200 `{"ip":get_local_ip(),"port":PORT,"wsPort":WS_PORT,"url":"http://<ip>:<PORT>"}`.
**See 5.1: with the auth guard, the frontend's `DatasetStore._checkServer()` gets 401 -> `isDesktopMode=false`.**

**E24 GET /api/online-users** - G401. Caller: websocket.js:73. 200
`{"users":[names...],"details":[{"username","ip","hostname","connected_at"}...]}`. `details` = one entry per
distinct username among live WS clients (first connection wins, in client-list order); if the caller is not
connected via WS an entry is appended: `{username, ip:<HTTP peer ip>, hostname:<same ip>, connected_at:<now>}`.
`users` = usernames of `details` in the same order. `connected_at` = `datetime.now().isoformat()` (local naive,
`YYYY-MM-DDTHH:MM:SS.ffffff`; Python drops `.ffffff` when microsecond==0). `hostname` = `getfqdn(ip)` at WS connect.

**E25 GET /api/logs** - admin, G403. Caller: none. Query `category` (default `all`; `system|auth|crud`, else
empty result), `limit` (default 200; bad int -> dropped connection), `level` (exact match e.g. `INFO`). 200
`{"entries":[{"timestamp","category","level","message"}],"total":len(entries),"logDir":"<abs path>"}`.
Reads last `limit*2` lines of each selected file, splits `' | '` into 4, sorts by `timestamp` string descending
(stable; ties keep file order system, auth, crud), truncates to `limit`.

### 2.7 DB read endpoints (`/api/db/*`)

Common: if the DB module is missing v1 returns `503 {"error":"SQLite modulu yuklu degil"}`; keep for "DB failed
to open". Query ints are parsed with Python `int()` (accepts surrounding spaces and `+5`). `pages` =
`(total+limit-1)//limit` (floor division; `limit=0` -> ZeroDivisionError -> 500
`"integer division or modulo by zero"`; for changelog guarded by `total>0`). `offset=(page-1)*limit` (negative
OFFSET behaves as 0 in SQLite). No clamping of `limit` (a huge `limit` dumps the table).

**E26 GET /api/db/integrity** - G401 -> not admin `403 "Sadece admin butunluk kontrolu yapabilir"` -> 503 -> 500.
Path is actually `/api/db/integrity`. Caller: none. `db.check_integrity()`:
`{"verses","roots","verse_roots","derived_words","root_translations","change_log","ui_translations",
"locale_meta":int, "fk_violations":[{table,rowid,parent,fkid}...] (PRAGMA foreign_key_check rows),
"orphan_roots":[root...], "missing_meanings":[root...],
"missing_translations":{"<lang>":{"count":N,"roots":[first 20 missing roots]}}, "healthy":bool}`.
`missing_translations` only for langs whose count `< total roots`; `healthy` = no fk violations, no orphans, no
empty meanings. Query shapes: see `get_integrity_report`.

**E27 GET /api/db/audit** - G401 (any role). Caller: datasets.js:117. `db.data_audit()`:
`{"score":float|0,"total_verses","total_roots","no_roots":[{"id","surah"}],"empty_meal":[{"id","surah"}],
"empty_dipnot_count","empty_tefsir":[{"id","surah"}],"empty_tefsir_count","empty_meaning":[root],
"empty_pronunciation":[root],"orphan_roots":[root],"undefined_roots":[root],"missing_translations":{"<lang>":
int},"fk_violations":int (count),"surah_summary":[{"surah","total","no_roots","no_meal","no_dipnot","no_tefsir"}]}`.
`score = round((filled_meal+filled_roots+filled_tefsir)/(total_verses*3)*100, 1)` (int `0` when no verses).
`surah_summary` grouped by `sure_no`, ordered by `sure_no`; `SUM(CASE...)` values are ints.

**E28 GET /api/db/stats** - G401. Caller: none (sync tab gets it embedded in E55). 200
`{"verses","roots","verse_roots","derived_words","translations","languages":[distinct lang],"change_log_entries"}`.

**E29 GET /api/db/changelog** - admin: no session `401 "Yetkisiz"`, not admin `403 "Sadece admin degisiklik
gecmisini gorebilir"`. Caller: datasets.js:136-145 (params `page,limit,search,table`). Query `table` (blank ->
none), `page` (1), `limit` (50), `search` (''). 200
`{"items":[{"id","table_name","record_id","action","field_name","old_value","new_value","changed_by","changed_at"}],
"total","page","limit","pages" (1 when total==0),"tables":[distinct table_name sorted]}`.
SQL: `WHERE table_name=? AND (record_id LIKE ? OR field_name LIKE ? OR old_value LIKE ? OR new_value LIKE ? OR
changed_by LIKE ?)` with `%search%`, `ORDER BY changed_at DESC` (**ties are in SQLite's choice; add
`, id DESC` in Rust** - `changed_at` has 1 s resolution). `LIKE` is ASCII case-insensitive only (same engine).

**E30 GET /api/db/export** - admin (401/403 `"Sadece admin JSON export yapabilir"`). Caller: datasets.js:599
(ignores body). `db.export_all()` writes `Frontend/quran_data.json` (`{"nodes":[...]}`), `Frontend/quran_roots.json`,
`Frontend/locales/roots_<lang>.json` per lang in `root_translations` (all `indent=2`). 200
`{"ok":true,"exported":{"quran_data":N,"quran_roots":N,"locale_roots":{"<lang>":N}}}`. 500 on IO error
(read-only install dir). Node/root shapes = E31/E32 (but `export_quran_data` keeps `roots:null` too).

**E31 GET /api/db/data** - **no auth**. Caller: data-loader.js:5. 200 `{"nodes":[...]}` ~ multi-MB (gzip path).
Per verse, `ORDER BY sure_no, ayet_no`, key order: `"id","surah" (''→ if NULL),"text"(=ayet),"translation"
(=meal or ''),"roots" (array in `position` order, **`null` when the verse has no roots**)`, then only when
truthy: `"dipnot"` (string), then for `dipnot_parsed`, `mapping_data`, `tefsir_popup` (in that order) the
**`json.loads` of the stored text** (field omitted if the stored text is not valid JSON), then `"audio"`.
Cached: `_cached('data', ...)`, see 2B.

**E32 GET /api/db/roots-dict** - **no auth**. Caller: data-loader.js:6. 200 object keyed by root (`ORDER BY root`,
byte order): `{"<root>":{"meaning":meaning_tr,"meaning_ar":str|'' ,"pronunciation":str|'' ,"derived":[{"word",
"meaning"}] (ORDER BY rowid; `[]` if none),"ayahs":[verse_id sorted as TEXT: "10:1" < "2:1"],"count":len(ayahs)}}`.
Cached (see 2B).

**E33 GET /api/db/verses** - G401 (any role). Caller: datasets.js:134. Query `page,limit,search,sort_by,sort_dir`.
Search `v.id LIKE OR v.ayet LIKE OR v.meal LIKE OR v.surah LIKE` with `%s%`. Sort: `sort_by=id` -> `ORDER BY
sure_no D, ayet_no D`; `sure_no|ayet_no|surah|meal` -> `ORDER BY v.<col> D`; anything else -> `sure_no ASC,
ayet_no ASC`; `D` = `DESC` iff `sort_dir=='desc'` else `ASC` (whitelist; never interpolate user input).
200 `{"items":[{"id","sure_no","ayet_no","surah" ('' if NULL),"ayet","meal"('' if NULL),"dipnot"('' if NULL),
"tefsir_popup"('' if NULL; raw text, not parsed),"roots":[root by position],"local_overrides":str|''}],"total",
"page","limit","pages"}`. `local_overrides` is the raw JSON text (`'{"meal": true}'`, Python default
separators) or `''`; the frontend parses it (`_dbParseOverrides`).

**E34 GET /api/db/roots-list** - G401. Caller: datasets.js:135. Sort whitelist `root|meaning_tr|pronunciation`,
default `root ASC`. Search `root/meaning_tr/pronunciation LIKE`. 200 `{"items":[{"root","meaning_tr","meaning_ar"
('' if NULL),"pronunciation"('' if NULL),"verse_count","derived_count"}],"total","page","limit","pages"}`.

**E35 GET /api/db/translations** - G401. Caller: datasets.js:137. Query `lang` (blank -> all), `page,limit,search`.
`ORDER BY lang, root`. 200 `{"items":[{"root","lang","meaning"}],"total","page","limit","pages","languages":
[distinct lang sorted]}`.

**E36 GET /api/db/root-translations/{lang}** - **no auth**. Caller: i18n.js:536 (lang = 2-letter lowercase, e.g.
`en`). Empty lang -> `400 "Dil kodu gerekli"`. 200 `{"<root>":{"meaning":str,"derived":[{"word","meaning"}]}}`
(`derived` key only when the root has translated derived words; roots in `root_translations` row order, i.e. PK
index order `(root,lang)`). Unknown lang -> `200 {}`.

**E37 GET /api/db/locales** - **no auth**. Caller: i18n.js:468. 200 array `ORDER BY lang`:
`[{"lang","name","native_name","flag","direction","besmele_audio"}]` (**snake_case, raw table columns**).

**E38 GET /api/db/locale/{lang}** - **no auth**. Caller: i18n.js:443 (lang e.g. `TR-tr`). `None` -> `404
{"error":"Dil bulunamadi"}`. 200 `{"meta":{"code","name","nativeName","flag","direction","besmeleAudio"},
"<key>":"<value>"...}` (**camelCase meta**; keys `ORDER BY key`, byte order; keys are flat dotted strings).

**E39 GET /api/db/root/{root}** - G401. Caller: none (grid edits use PUT). Not found -> `404 "Kok bulunamadi"`.
200 `{"root","meaning_tr","meaning_ar"(''),"pronunciation"(''),"derived":[{"id","word","meaning_tr"}],"verses":
[verse_id sorted as TEXT],"translations":{"<lang>":"<meaning>"}}`. Path param is unquoted UTF-8 (Arabic).

### 2.8 DB write endpoints

All write handlers: DB changes are committed per call; on exception the pending transaction is rolled back
(connection closed at request end) -> use a transaction + rollback in Rust. `change_log.changed_by` = session
username; trigger-generated rows get `changed_by='system'`.

**E40 POST /api/db/root** - admin (401 no session; `403 "Sadece admin kok ekleyebilir"`). Caller: datasets.js:567.
Body `{root, meaning_tr?, meaning_ar?, pronunciation?}` (defaults `''`). Falsy body or no `root` key ->
`400 "root alani gerekli"`. Existing -> `409 {"error":"Kok '<root>' zaten mevcut."}`. Root shorter than 2 chars
-> sqlite CHECK error -> `500` (text `CHECK constraint failed: length(root) >= 2`). Success **`201`**
`{"ok":true,"root":"<root>"}`. Effects: insert `roots`; trigger row `trg_roots_insert` (`INSERT`,`meaning_tr`,
new=meaning) + manual row `('roots',root,'INSERT','root',new=root,by=user)`.

**E41 PUT /api/db/verse/{id}** - not session 401; viewer `403 "Viewer rolunde duzenleme yapilamaz"`; editor and
admin. Caller: datasets.js:499 (one field per call). Body (falsy -> `400 "Gecersiz istek"`) any of
`{meal, dipnot, tefsir_popup}` strings (`null`/absent = untouched; `""` is a real update). `db.update_verse`:
verse missing or no field provided -> `404 "Ayet bulunamadi veya degisiklik yok"`. 200 `{"ok":true,"verse_id":"<id>"}`.
Effects: one `change_log` row per updated field `('verses',id,'UPDATE',<field>,old or '',new,user)`; UPDATE
`verses`; **unless user is literally `system` or `sync`**, `verses.local_overrides` is set to the merged JSON
`{"meal":true,...}` (`json.dumps(ensure_ascii=False)`, default separators) - this is what makes sync skip those
fields. No WS.

**E42 PUT /api/db/verse/{id}/roots** - admin (401; `403 "Sadece admin ayet koklerini duzenleyebilir"`). Caller:
datasets.js:495. Body must have key `roots` (falsy body or missing -> `400 "roots alani gerekli"`); `roots`
array of str. `verse_id` = unquote(path with `/api/db/verse/` and `/roots` removed by `str.replace`). Errors
(ValueError -> **400** with message): `Ayet '<id>' bulunamadi.`, `Kok '<root>' sozlukte bulunamadi. Once
sozluge ekleyin.`; other -> 500 (e.g. duplicate root in the list -> UNIQUE violation, rolled back). 200
`{"ok":true,"verse_id":"<id>"}`. Effects: validate all non-empty roots exist; `DELETE verse_roots`; insert
non-empty ones with `position = index in the submitted list` (empty strings skipped but consume an index);
trigger rows for each insert/delete (`verse_roots`, field `root`, `changed_by='system'`); manual row
`('verse_roots',id,'UPDATE','roots',old=",".join(old),new=",".join(new),user)`.

**E43 PUT /api/db/root/{root}** - admin (401; `403 "Sadece admin kok duzenleyebilir"`). Caller: datasets.js:504
(`{meaning_tr}` or `{meaning_ar}` or `{pronunciation}` one at a time). Falsy body -> `400 "Gecersiz istek"`.
No updatable field present -> `404 "Kok bulunamadi veya degisiklik yok"`. **Otherwise always 200
`{"ok":true,"root":"<root>"}` even if the root does not exist** (UPDATE hits 0 rows; the manual change_log
INSERT..SELECT also inserts nothing). Effects when it exists: manual row `('roots',root,'UPDATE','manual',
old=meaning_tr,new=(meaning_tr param or ''),user)` and the UPDATE (trigger row added when meaning_tr/meaning_ar
changed).

**E44 DELETE /api/db/root/{root}** - admin (401; `403 "Sadece admin kok silebilir"`). Caller: datasets.js:586.
ValueError -> **400**: `Kok '<root>' bulunamadi.` or `Kok '<root>' <N> ayette kullaniliyor. Once ayet
koklerinden kaldirin.`. 200 `{"ok":true,"root":"<root>"}`. Effects: delete `derived_words`, `root_translations`,
`roots`; trigger row (`DELETE`,`meaning_tr`) + manual row `('roots',root,'DELETE','root',old=root,user)`.

**E45 PUT /api/db/locale/{lang}** - admin (401; `403 "Sadece admin duzenleyebilir"`). Caller: none. Body must be a
non-empty object (`400 "Gecersiz JSON"`). 200 `{"ok":true,"lang":"<lang>","count":N}` (N = number of string
entries other than `meta`). Effects: if `meta` truthy `INSERT OR REPLACE locale_meta(lang,name,native_name,flag,
direction default 'ltr',besmele_audio)` from `meta.{name,nativeName,flag,direction,besmeleAudio}`; `DELETE
ui_translations WHERE lang`; insert all string-valued keys (non-strings skipped); change_log row
`('ui_translations',lang,'UPDATE','count',str(N),user)`.

**E46 GET /api/db/overrides** - admin, G403. Caller: none. Intended: `{"ok":true,"overrides":[{"id","surah"
(may be null),"ayet_no","overrides":{field:true}}],"total":N}` from `get_all_overrides()` (`local_overrides IS NOT
NULL AND TRIM != ''`, unparseable/empty skipped, natural row order). **[BUG] v1 references an undefined name
`_db` (should be `quran_db`): the handler always returns `500 {"error":"name '_db' is not defined"}`.** See 5.3.

**E47 POST /api/db/override** - admin, G403. Caller: datasets.js:1215 (action `clear` only, from the context
menu). Body `{verse_id, field, action? ('set' default; `clear`)}`; falsy -> `400 "Gecersiz istek"`; missing id or
field -> `400 "verse_id ve field gerekli"`; field not in `ayet|meal|dipnot|tefsir_popup` -> `400 {"error":"Gecersiz
alan: <field>"}`; verse missing -> `404 "Ayet bulunamadi"`. Intended 200 `{"ok":true,"verse_id","field","action"}`
(action echoed raw; anything but `clear` is treated as set). **[BUG] v1: NameError `_db` -> `500 "name '_db' is
not defined"`; and even with the name fixed the `change_log` insert uses action `OVERRIDE`/`OVERRIDE_CLEAR`
which violates the table's CHECK constraint -> 500.** Intended effect: set/remove `local_overrides[field]`
(stored `NULL` when the dict becomes empty), + change_log row.

### 2.9 Sync (`/api/sync/*`, all admin, G403) - details in section 3

**E48 GET /api/sync/status** - Caller: datasets.js:125 (sync tab). 503 `"SQLite modulu yuklu degil"`. 200
`{"db_path":"<abs>","db_size":bytes,"backups":[{"name","size","date"(iso local mtime)}] (first 10),"stats":E28
object,"has_sync":bool,"surah_count":114}`. Backups = `*.db` in `backups/`, sorted by name descending.
**This is a static status call, not job progress.**

**E49 GET /api/sync/backups** - Caller: none. 200 `{"backups":[...all, same item shape...]}`.

**E50 POST /api/sync/backup** - Caller: datasets.js:1072 (body `{}`, ignored). Creates `backups/`, name
`quran_backup_<YYYYmmdd_HHMMSS>.db` (local time), SQLite online backup of the live DB (includes WAL contents).
200 `{"ok":true,"backup":"<name>","size":bytes,"date":"<iso now>"}`; failure `500 {"error":..}` (partial file
removed). No change_log, no WS.

**E51 POST /api/sync/scan** - Caller: datasets.js:1106 (called 114x sequentially, `{sure_no:n}`). See 3.3.
**E52 POST /api/sync/fix** - Caller: datasets.js:1137. See 3.4.

**E53 POST /api/sync/notify** - Caller: datasets.js:1150. Body optional (`None` -> `{}`): `{message?,
total_fixes?}` echoed raw, defaults `"Veritabani guncellendi"` / `0`. Broadcast to all WS clients (incl. caller):
`{"type":"db_sync","username":<admin>,"message":..,"total_fixes":..,"timestamp":"<iso now>"}`. 200
`{"ok":true,"notified":<number of distinct online usernames>}`.

**E54 POST /api/sync/ai-key** - Caller: datasets.js:1094. Body `{api_key, model?}`; missing -> `400 "api_key
gerekli"`. Stores the key (and optional model) in process memory (`set_ai_key`); 200 `{"ok":true}`; no AI module
-> `503 "AI modulu yuklu degil"`. Not persisted; nothing is logged but the fact.

**E55 POST /api/sync/ai-key-test** - Caller: key-manager.js:53 (`data.ok`, `data.error`). Body `{api_key}`
(`400 "api_key gerekli"`); `503 "ai_parser modulu yuklu degil"`. Does one live call (3.5). **[BUG] v1 returns
`parser.test_key()` which is a Python tuple -> JSON array `[true,"OK"]` / `[false,"<msg>"]`; the frontend reads
`data.ok` (undefined) so it always concludes "invalid key".** Exception path returns `200 {"ok":false,
"error":"<msg with key masked as first4****last4>"}`. Recommended Rust: always `200 {"ok":bool,"error":str}`.

**E56 GET /api/sync/parser-status** - Caller: datasets.js:1166. 200 `{"exists":false,"mode":"extract-only",
"ai_available":bool}` (`ai_available` = HTTP client lib importable -> `true` in Rust); when the AI module is
missing `{"exists":false,"ai_available":false}`.

(E01-E56: auth 8, notes 3, datasets 7, locale files 3, roots 1, info/online/logs 3, db read 14, db write 6,
overrides 2, sync 9 = 56.)

---------------------------------------------------------------------------------------------------

## 2A. WebSocket server (`WebSocketServer`, desktop_app.py:598)

- **Separate raw TCP listener** on `(HOST, WS_PORT)` (default 8081; `auto_port` => first free from HTTP port+1).
  Thread per connection. Bind failure only logs `WebSocket portu kullanilamadi`; `_running` stays false and
  `broadcast()` becomes a no-op while HTTP still works.
- Frontend URL (websocket.js:5): `ws://<location.hostname>:<wsPort>/ws?token=<authToken>` with `wsPort =
  DatasetStore._wsPort || (location.port + 1)`. `_wsPort` comes from `/api/info` (see 5.1; currently falls
  back to port+1). **PLAN.md's "same port" WS would break this unless `/api/info` is public or WS also listens on
  port+1.** The path is ignored by the server (any path accepted). Frontend only connects when `isDesktopMode`
  and a token exists; reconnects every 3 s after close.
- Handshake: single `recv(4096)`; if lowercased request lacks `upgrade: websocket` -> close silently. `token`
  from the query string (`parse_qs`) -> `_lookup_session` (refreshes `last_seen`); no token/invalid ->
  `HTTP/1.1 401 Unauthorized\r\n\r\n` then close. Missing `Sec-WebSocket-Key` -> close. Reply `101` with
  `Upgrade`, `Connection`, `Sec-WebSocket-Accept` (SHA1+GUID) only (no subprotocol/extensions). **No Origin or
  Host check.** Not subject to the HTTP Host allow-list.
- Registered client: `{sock, session (live dict), ip (peer), hostname (socket.getfqdn(ip), reverse DNS, may be
  slow), connected_at (iso now)}`.
- Frames: client frames parsed (masking, 126/127 lengths); text payloads ignored; ping(0x9) answered with pong;
  close(0x8) ends; **no fragmentation support, no server pings, no read timeout**. Server sends unmasked FIN
  text frames.
- Messages (all `json.dumps(...)` with **default** settings: `ensure_ascii=True`, `", "`/`": "` separators; any
  JSON-equivalent encoding is fine since the client uses `JSON.parse`):
  1. on connect (to everyone except the new socket): `{"type":"user_joined","username":"<u>","online":[distinct
     usernames incl. the new one, unordered (python set)]}`
  2. on disconnect (after removal, to all remaining): `{"type":"user_left","username":"<u>","online":[...]}`.
     Sent for each closing connection even if the same user has another connection open (then `online` still
     contains the user).
  3. `{"type":"dataset_saved","name":str,"username":str}` - after `POST /api/dataset/{name}` response.
  4. `{"type":"dataset_deleted","name":str,"username":str}` - after `DELETE /api/dataset/{name}`.
  5. `{"type":"dataset_renamed","oldName":str,"newName":str,"username":str}` - `POST /api/dataset-rename`.
  6. `{"type":"dataset_duplicated","sourceName":str,"newName":str,"username":str}` - `POST /api/dataset-duplicate`.
  7. `{"type":"db_sync","username":str,"message":any,"total_fixes":any,"timestamp":"<iso now>"}` - `POST
     /api/sync/notify` only.
- Broadcast goes to **all** clients, including the one who triggered the HTTP call. No broadcast for: DB editor
  edits, root/locale saves, sync scan/fix/backup, user changes, notes.
- The frontend handles only `user_joined`, `user_left` (toast + `online` list) and `db_sync` (toast `msg.username`,
  `msg.message`, `msg.total_fixes`); `dataset_*` messages are received and ignored (no handler).
- Online tracking = the client list (no heartbeat): a connection disappears when a send fails or recv errors.
  `online_users()` = distinct `session.username` (set order); `online_users_detail()` = first client per
  username, keys `username, ip, hostname, connected_at`.

---------------------------------------------------------------------------------------------------

## 2B. db.py functions (become Rust repository functions) and caching

All take an optional `conn`; default = the calling thread's connection (`get_db()`: per-thread connection,
schema/migrations initialised once under a lock). `change_log` writes are explicit unless "trigger".

| Function | What it does / returns |
|---|---|
| `get_db()/close_db()` | per-thread connection; closed at the end of each HTTP request thread. Rust: pool or `Mutex<Connection>` per write + read-only pool; always set `foreign_keys=ON`, `busy_timeout=10000`, WAL. |
| `backup_db(dest)` | SQLite online backup (`Connection.backup`) to `dest`; deletes `dest` on failure. |
| `export_quran_data/export_quran_roots/export_locale_roots/export_all` | rebuild `Frontend/quran_data.json`, `quran_roots.json`, `locales/roots_<lang>.json` (`indent=2`); `export_all` -> `{quran_data:n, quran_roots:n, locale_roots:{lang:n}}`. |
| `get_root(key)` | (unused by HTTP) row + `derived` + `verse_count`. |
| `update_root(key, meaning_tr, meaning_ar, pronunciation, user)` | manual change_log INSERT..SELECT then `UPDATE roots SET <provided>`; returns False only if no field given (see E43). |
| `save_roots_bulk(data, user)` | -> `(added, updated, removed)`; see E22. |
| `get_verse_roots(id)` / `set_verse_roots` | (unused by HTTP). |
| `save_root_translations(lang, data, user)` | -> `(added, updated)`; skips `_meta` and roots not in `roots`; upsert `root_translations`; for each `derived[{word,meaning}]` with both truthy and an existing `derived_words(root,word)` row `INSERT OR REPLACE derived_translations`; one change_log row `('root_translations',lang,'UPDATE','count',"added=A,updated=U",user)`. |
| `check_integrity()` | `get_integrity_report` (E26). |
| `get_change_log(table_name, limit, page, search)` | E29. |
| `get_stats()` | E28 (7 COUNT/DISTINCT queries). `languages` = `SELECT DISTINCT lang FROM root_translations` (no ORDER BY). |
| `data_audit()` | E27 (about 10 queries; copy SQL verbatim). |
| `get_full_data()` | **cached** `_cached('data', _build_full_data)`: 2 queries (`verse_roots ORDER BY verse_id, position`; `verses ORDER BY sure_no, ayet_no`) -> E31. |
| `get_full_roots()` | **cached** `_cached('roots', _build_full_roots)`: 3 queries -> E32. |
| `get_root_translations(lang)` | E36 (N+1 query on `derived_words JOIN derived_translations`; may be one JOIN). |
| `list_ui_languages()` | `SELECT * FROM locale_meta ORDER BY lang` -> list of raw-column dicts (E37). |
| `get_ui_locale(lang)` | `None` if no `locale_meta` row, else meta (camelCase) + `ui_translations` ORDER BY key (E38). |
| `save_ui_locale(lang, data, user)` | E45; returns count. |
| `list_verses/list_roots/list_translations` | E33/E34/E35 (pagination + whitelist sort; per-row sub-queries for roots/counts). |
| `update_verse(id, meal, dipnot, tefsir_popup, user)` | E41; returns bool. |
| `_get_overrides_dict/get_local_overrides/set_local_override/clear_local_override/get_all_overrides` | override helpers (E46/E47). |
| `update_verse_roots(id, roots, user)` | E42; raises ValueError (->400). |
| `add_root(key, ...)` | E40; ValueError if exists (->409). |
| `delete_root(key, user)` | E44; ValueError if missing or in use (->400). |
| `get_root_detail(key)` | E39; `None` -> 404. |

**Caching (`_cached`)**: results of `get_full_data` and `get_full_roots` are stored per name together with
`PRAGMA data_version` read on a dedicated long-lived read-only "watcher" connection (`data_version` changes when
*another* connection commits, so any write from a request thread or from `sync_check`'s own connection
invalidates it). If an explicit `conn` is passed the cache is bypassed. Rust equivalent: cache the serialised
JSON bytes keyed by `data_version` (read on a connection that never writes) or invalidate on every write path
including sync fixes and `export`; also cache the gzip bytes, since E31 is several MB and fetched at every start.
Connection also invalidates on external edits to `quran.db` (e.g. `json_to_sqlite.py` runs).

---------------------------------------------------------------------------------------------------

## 3. Sync subsystem: `/api/sync/*`, `sync_check.py`, `ai_parser.py`

### 3.1 What it is
Compares the DB (`verses.ayet|meal|dipnot`, tefsir presence) with the public site
`https://www.suleymaniyevakfimeali.com/Meal/<slug>.htm` and optionally repairs the DB. **Synchronous, per-surah,
stateless.** There is no background job, no thread, no server-side progress and no job id: the frontend drives a
loop of 114 sequential `POST /api/sync/scan {sure_no:n}` calls (datasets.js:1103), shows its own progress bar,
then for each surah with `fix_count>0` calls `POST /api/sync/fix {sure_no}` sequentially, then `POST
/api/sync/notify`. `/api/sync/status` is only the DB/backup summary (E48). Each request blocks its handler
thread for the duration of the HTTP fetch (typically 0.5-3 s; worst case 30 s fetch timeout, or with an AI key
configured 30 s + 120 s discovery + 30 s retry + 120 s extraction).

### 3.2 External HTTP calls
1. Site fetch (`fetch_surah_page`): `GET https://www.suleymaniyevakfimeali.com/Meal/<url_quote(slug, safe='_-')>.htm`
   with python-requests defaults (UA `python-requests/x`, `Accept-Encoding: gzip, deflate`, redirects followed,
   timeout 30 s), response decoded forcibly as UTF-8. Accepted only if status 200 **and `len(text) > 15000`
   characters**. Slugs are in `SURAH_SLUGS` (114 entries, some non-ASCII e.g. `Al-i_İmran`, `Şuara`; encoded as
   UTF-8 percent escapes; `_` and `-` unescaped). Verse counts in `SURAH_VERSE_COUNTS`. Copy both tables verbatim
   (they are Unicode-escaped in the source).
2. AI fallback (only when a key was posted via E54 in this process): the Claude API Messages endpoint
   (constant `*_API_URL` at the top of `ai_parser.py`), headers `x-api-key: <key>`, version header
   `2023-06-01`, `content-type: application/json`, JSON body `{model, max_tokens, system, messages:[{role:
   "user", content}]}`; model = request `model` or `DEFAULT_MODEL` constant in `ai_parser.py`; `max_tokens` 8192
   (extraction), 1024 (URL discovery), 32 (key test); timeouts 120 s / 120 s / 30 s. Response text =
   `content[0].text` if `content[0].type=="text"`. Errors are scrubbed: the key replaced by `first4****last4`
   (`****` if shorter than 12), plus regexes for `sk-ant-[A-Za-z0-9_-]{20,}` -> `sk-ant-****` and
   `AIzaSy[A-Za-z0-9_-]{30,}` -> `AIzaSy****`. The prompts (Turkish) are in `ai_parser.py` (`extract_verses`,
   `discover_new_url`); the page is trimmed first (`_trim_html`: drop head/script/style/comments, replace 17
   prompt-injection regexes with `[BLOCKED]`, collapse blank lines, cut to 60000 chars). **AI output is only parsed
   as JSON (`re.search(r'\{[\s\S]*\}')`), never executed.**
3. No other outbound calls from these endpoints (the update checker is a desktop-bridge feature, not HTTP).

### 3.3 `POST /api/sync/scan` (E51) details
Admin G403; `_HAS_SYNC` false -> `503 "sync_check modulu yuklu degil"`; falsy body -> `400 "sure_no gerekli"`;
`sure_no = int(body.get('sure_no',0))` (accepts `"5"`, `5.9`->5; garbage -> `500` with Python message), outside
1..114 -> `400 "Gecersiz sure numarasi"`. (Docstring mentions `start/end`; not implemented.)
Flow: fetch page -> none: **HTTP 200** `{"sure_no","slug","expected","status":"error","error":"Sayfa alinamadi",
"diffs":[],"fixes":[]}`; `parse_surah_page` -> None: 200 same with `"error":"HTML parse hatasi"`; else open the
DB (separate raw connection, tuple rows), `compare_surah`, close.
200 `{"sure_no","slug","expected","site_count","status":"ok","diff_count","fix_count","skipped_count",
"type_counts":{"<TYPE>":n},"parse_method":"builtin"|"ai_extract"|"failed","diffs":[first 50],"fixes":[{"id":
"2:5","fields":["meal",...]}] (all fixes, field names = keys of the fix entry except `id`, in insertion order),
"skipped":[first 20]}`. Exceptions -> `500 {"error":...}`. `parse_method` is read from a module global
(`_last_parse_method`, racy across threads: return it from the parse function in Rust).
Frontend reads `diff_count, fix_count, skipped_count, type_counts, slug, sure_no, status, error`; badge helper also
looks for `*_EKSTRA` keys (never produced).
**No DB writes.**

### 3.4 `POST /api/sync/fix` (E52) details
Same validation as scan. Re-fetches and re-compares live (independent of any previous scan). Page missing ->
`502 {"error":"Sure <n> sayfasi alinamadi"}`; parse failure -> `502 {"error":"Sure <n> parse hatasi"}`; no fixes ->
200 `{"ok":true,"sure_no","updated":0,"skipped_count","message":"Duzeltilecek fark yok"}` (no `slug`); else
`apply_fixes` and 200 `{"ok":true,"sure_no","slug","updated":<sum of rowcount>,"diff_count","skipped_count"}`.
`apply_fixes`: for each fix `UPDATE verses SET <ayet|meal|dipnot|dipnot_parsed|mapping_data|tefsir_popup columns
present> WHERE id=?`; single commit. **No change_log rows, no `local_overrides` change, no WS broadcast** (the UI
calls notify separately). log_system line `Sync fix uygulandi`.

### 3.5 Algorithms to port (sync_check.py)
- `_builtin_parse(html, n)`: parse HTML; `span.qrHeader`, `div.qrText`, `div.trText` lists must have equal
  length else `None`. Per triple: header text `.strip()`; if index 0 and `'TEF' in header.upper()` and no `/` ->
  skip (besmele); regex `(\d{1,3})\s*/\s*(\d{1,3})` first match -> (surah, ayet); skip if surah != n;
  `ayet = qr.get_text().strip()`; `raw = tr.get_text().replace('\xa0',' ').strip()`; `_split_meal_dipnot(raw)`:
  `re.search(r'\n\s*\n\s*\n?\s*\[[\d]*\*\]')` -> `(text[:m.start()].strip(), text[m.start():].strip())`, else
  `(text,"")`; `has_tefsir = 'TEF' in header.upper() and '/' in header`. Result dict keyed by ayet no.
  **`get_text()` with Python `html.parser` keeps every text node verbatim including newlines/indentation, which
  the split regex depends on** - html5ever (`scraper`) must be verified against recorded pages.
- `parse_surah_page`: builtin result accepted if `len >= expected*0.9`; else AI extraction (if key) accepted if
  `len >= expected*0.5` (verse dict keys converted to int); else `None`, method `"failed"`.
- `compare_surah(db, n, site)`: DB side `SELECT id, ayet_no, ayet, meal, dipnot, dipnot_parsed, mapping_data,
  tefsir_popup, local_overrides FROM verses WHERE sure_no=? ORDER BY ayet_no`. Diff types produced: `AYET_SAYISI`
  (`{"type","sure","detail":"Site=..., Beklenen=..., DB=..."}`), `DB_EKSIK`, `SITE_EKSIK`
  (`{"type","id","detail"}`), `AYET_BOS|AYET_FARKLI|MEAL_BOS|MEAL_FARKLI` (`{"type","id","field","db"[:60],
  "site"[:60]}`), `DIPNOT_BOS` (`{"type","id","field","site"[:60]}`), `DIPNOT_FARKLI`, `TEFSIR_BOS`
  (`{"type","id","field","site":"Sitede tefsir mevcut"}`); skipped (local override on the field): `{"id","field",
  "type":"OVERRIDE","db","site"}` (tefsir variant has only `id,field,type`). Equality = `texts_match`
  (whitespace/NBSP/quote normalisation via `normalize_text`/`deep_normalize`, `[N*]` marker spacing, length ratio
  `>= 0.90`, first-80/last-80 char equality). `fix_entry` keys in insertion order: `id, ayet?, meal?, dipnot?,
  dipnot_parsed?, mapping_data?, tefsir_popup?` (the re-parse of an existing dipnot may append
  `dipnot_parsed` after `mapping_data`). `parse_rich_text` (Turkish surah-name + `n/range` regex with Unicode
  classes, `SURAH_NUMBERS` map with `_normalize` transliteration) produces `segments`/`connections`; JSON stored in
  DB columns uses Python `json.dumps(..., ensure_ascii=False)` default separators.
- Port size: `compare_surah` ~150 lines, `parse_rich_text`+helpers ~100 lines, tables ~120 lines, HTTP+parse ~80.

### 3.6 Porting complexity estimate (sync only)
Medium-high, the riskiest non-CRUD part. Estimate 1-1.5 person-days for scan/fix/backup/notify/status with
`reqwest` (rustls) + `scraper` + `regex` + `rusqlite`, +0.25-0.5 day for the AI fallback (`reqwest` JSON, regex
sanitizer, key scrubbing) and key test, +0.5 day for golden-test fixtures (download all 114 pages once, store
HTML, record Python `scan` JSON per surah, compare field by field). Hard parts: HTML-parser text fidelity,
Python regex vs Rust `regex` (no look-around is used; Unicode classes `\s`, `\d` are Unicode in both), `str.strip()`
whitespace set, `texts_match` float comparison, ordering of dict keys in outputs. The feature needs live network
access, so it cannot be covered by offline tests without fixtures; recommend keeping it behind the same admin
endpoints and shipping the fixtures in `tests/`.

---------------------------------------------------------------------------------------------------

## 4. Python-specific traps for the port

### 4.1 JSON
- Compact separators and `ensure_ascii=False` for HTTP; WS uses Python defaults (irrelevant to JS).
- Key order = insertion order (use `preserve_order`; structs for fixed shapes). `/api/db/locale/{lang}` puts
  `meta` first, then keys sorted bytewise.
- `None` vs missing: `roots` is always present in E31 nodes (`null` when none) while `dipnot`, `dipnot_parsed`,
  `mapping_data`, `tefsir_popup`, `audio` are **omitted** when empty/NULL/invalid-JSON. List endpoints coalesce
  NULL to `''` (`surah`, `meal`, `dipnot`, `tefsir_popup`, `local_overrides`, `meaning_ar`, `pronunciation`)
  except `get_all_overrides.surah` (raw, may be `null`) and `locale_meta` columns (NOT NULL).
- `tefsir_popup`, `dipnot_parsed`, `mapping_data` are stored as JSON **text**: E31 returns them parsed (objects/
  arrays), E33 returns `tefsir_popup` as the raw string, sync writes them as text.
- Dataset/notes/locale reads re-serialise parsed JSON (indentation lost; big ints stay exact in Python;
  `serde_json` without `arbitrary_precision` would turn >u64 ints into floats; floats like `1e22` print as
  `1e+22` in Python vs `1e22` in Rust - both valid).
- Numbers: Python ints stay ints (`score` is `0` int when there are no verses, else float with one decimal,
  `sizeKB` is always float: `0.0` not `0`).

### 4.2 `round(x, 1)`
Used for `score`, `sizeKB`. Python rounds exact binary value half-to-even (`round(0.25,1)==0.2`,
`round(1.25,1)==1.2`, `round(0.75,1)==0.8`); sizes `k/1024` hit exact ties. Rust `f64::round` rounds ties away
from zero -> wrong. Use `format!("{:.1}", x).parse::<f64>()` (exact, ties-to-even) or `(x*10.0).round_ties_even()/10.0`.
Dates: `time.strftime('%d.%m.%Y %H:%M', time.localtime(mtime))` local timezone.

### 4.3 Sorting / collation
- `sorted(os.listdir())` = codepoint order of file names (not locale, not case-folded).
- SQLite `ORDER BY` on TEXT = BINARY (byte order of UTF-8): `verse_id` sorts as text (`"1:10" < "1:2"`; used by
  `ayahs`, `verses` lists in E32/E39); `ORDER BY root`/`key`/`lang` bytewise. Do not add a collation or natural
  sort. `list_verses` default order uses integer `sure_no, ayet_no`.
- `ORDER BY changed_at DESC` has ties (second resolution) -> add `id DESC`.
- `SELECT DISTINCT lang` without ORDER BY (`get_stats.languages`, audit/integrity loops) - order follows the query
  plan; keep the same SQL.
- `online` lists come from a Python `set` (unordered) - any order is fine; `/api/online-users` order is
  connection order.

### 4.4 Strings, case, URLs
- Usernames: stored as typed; login/create-duplicate check use `.lower()` (Unicode full lowercasing - Rust
  `to_lowercase()` matches, incl. `İ` -> `i̇`); delete/update-role/change-password/notes use **exact** match.
  Session carries the canonical stored name.
- Passwords: login does not strip; create-user strips (see E05).
- Path params: `unquote` keeps `+`; decode as UTF-8 with replacement (not an error); Arabic root keys and
  Turkish dataset names arrive percent-encoded (`encodeURIComponent`). Do not use a form decoder for paths, do use
  one (with blank-drop) for query values.
- `_safe_name`: NFC-normalise before validation and for the on-disk name (macOS/NFD input), `isalnum` semantics
  (see 2.3), Windows-reserved names, `..` anywhere, no leading dot, 200 char cap, spaces and parentheses allowed.
- Trailing slashes / extra path segments are not normalised; `POST` routes are exact-match on path **plus
  query**.
- `Content-Disposition` of E18 and ASCII-only header limits (v1 fails for non-Latin-1).
- Timestamps: server local time, no tz: `%Y-%m-%dT%H:%M:%S` (datasets), `isoformat()` with microseconds
  (WS, online-users, backup `date`, notify). SQLite `change_log.changed_at` = `datetime('now','localtime')`.

### 4.5 Concurrency / transactions
- v1 had per-thread sqlite connections and an implicit transaction opened by the first write; an exception
  mid-way left the transaction pending until the request thread's connection was closed (= rollback). Use
  explicit transactions (`save_roots_bulk`, `save_ui_locale`, `update_verse_roots`, `save_root_translations`,
  `delete_root`) so partial writes never persist.
- `users.json` and notes/dataset files are read-modify-write with no lock; Rust should serialise per file
  (mutex) but keep the atomic tmp+rename write for `users.json` (mode 0600).
- Sessions/rate-limit/WS client list are process-global mutable state guarded by locks; `_sessions` is read
  without a lock in v1.

### 4.6 Misc behaviour that is easy to forget
- Everything non-JSON-error from the framework (421, static 404/301/304) is HTML.
- `GET /api/db/data`, `/roots-dict`, `/locales`, `/locale/*`, `/root-translations/*` are **unauthenticated**
  (web-mode and pre-login i18n depend on it). `/api/info` is authenticated (5.1).
- `GET /api/db/audit`, `/stats`, `/verses`, `/roots-list`, `/translations`, `/root/*` are readable by any role;
  `/changelog`, `/integrity`, `/export`, `/overrides`, `/logs`, all `/api/sync/*` are admin only.
- 403 vs 401 inconsistency: `GET /api/auth/users`, user PUT/DELETE, dataset-rename/duplicate, all sync/override/
  logs endpoints answer 403 for "no session"; the rest answer 401.
- `HEAD` on API paths -> 404 (static handler).
- Error-text accent inconsistency list (copy exactly): `Geçersiz istek` (auth, rename/duplicate), `Gecersiz
  istek` (db write endpoints, override), `Geçersiz veri` (notes), `Geçersiz JSON` (dataset save), `Gecersiz JSON`
  (locale save, roots, db locale), `Bulunamadi` (404 generic and dataset/locale get), `Bulunamadı`
  (download), `Kaynak bulunamadı`, `Kullanıcı bulunamadı`.
- Logging calls (auth/crud/system) are not part of the API contract but `/api/logs` reads the files.

---------------------------------------------------------------------------------------------------

## 5. Decisions needed (v1 defects that affect the contract)

### 5.1 `GET /api/info` requires a session but its callers send none
Since commit 4b773d1 (v1.5.1) `_server_info` returns 401 without a session. `DatasetStore._checkServer()`
(data-store.js:8) and `settings.js:88` call it with plain `fetch` (no `Authorization`). Consequences in v1.5.2:
`_serverOk=false` -> `isDesktopMode=false` (loading.js:107: no login/WebSocket/server datasets, web/WebDB mode)
and `_wsPort` stays null (WS falls back to `location.port + 1`). Options: (a) strict parity (keep 401; keep WS on
port+1), (b) make `/api/info` public (restores desktop mode; then `wsPort` is honoured and the PLAN.md "WS on
the same port" becomes possible by returning that port). Needs an owner decision; it changes UI behaviour either
way.

### 5.2 `POST /api/sync/ai-key-test` returns an array
See E55. Recommend `{"ok":bool,"error":str}` (this is what key-manager.js expects).

### 5.3 Override endpoints are dead in v1
E46/E47 always fail with NameError (`_db`), and the change_log CHECK (`INSERT/UPDATE/DELETE` only) would reject
`OVERRIDE`/`OVERRIDE_CLEAR` anyway. The frontend context menu (datasets.js:1215) therefore never works in v1.
Decide: implement the intended behaviour (and log with action `UPDATE`, field `override:<field>`), or return the
v1 500. Note that `PUT /api/db/verse/*` does set `local_overrides`, and sync honours it.

### 5.4 `PUT /api/db/root/{root}` reports success for unknown roots; `PUT /api/auth/user/{u}` demotes on bad body
Keep for parity or fix (both low-risk). Recommend fix: 404 for unknown root; 400 for missing role.

---------------------------------------------------------------------------------------------------

## 6. Endpoint index (56)

| # | Method + path | Auth | Frontend caller |
|---|---|---|---|
| E01 | POST /api/auth/login | none (rate-limit) | auth.js:24 |
| E02 | POST /api/auth/logout | none | auth.js:59 |
| E03 | GET /api/auth/me | session | auth.js:152, loading.js:126 |
| E04 | GET /api/auth/users | admin (403) | auth.js:74 |
| E05 | POST /api/auth/users | admin (403) | auth.js:107 |
| E06 | PUT /api/auth/user/{u} | admin (403) | auth.js:129 |
| E07 | DELETE /api/auth/user/{u} | admin (403) | auth.js:124 |
| E08 | POST /api/auth/change-password | session | auth.js:141 |
| E09 | GET /api/notes | session | notes.js:11 |
| E10 | POST /api/notes | session | notes.js:24 |
| E11 | DELETE /api/note/{id} | session | notes.js:71 |
| E12 | GET /api/datasets | session | data-store.js:64 |
| E13 | GET /api/dataset/{n} | session | data-store.js:51 |
| E14 | POST /api/dataset/{n} | editor+ | data-store.js:35 |
| E15 | DELETE /api/dataset/{n} | editor+ | data-store.js:79 |
| E16 | POST /api/dataset-rename | editor+ (403) | none |
| E17 | POST /api/dataset-duplicate | editor+ (403) | none |
| E18 | GET /api/download/{n} | session / ?token | none |
| E19 | GET /api/locales | session | none |
| E20 | GET /api/locale/{n} | session | none |
| E21 | POST /api/locale/{n} | editor+ | none |
| E22 | POST /api/roots | admin | none |
| E23 | GET /api/info | session (!) | data-store.js:8, settings.js:88 |
| E24 | GET /api/online-users | session | websocket.js:73 |
| E25 | GET /api/logs | admin (403) | none |
| E26 | GET /api/db/integrity | admin | none |
| E27 | GET /api/db/audit | session | datasets.js:117 |
| E28 | GET /api/db/stats | session | none |
| E29 | GET /api/db/changelog | admin | datasets.js:136 |
| E30 | GET /api/db/export | admin | datasets.js:599 |
| E31 | GET /api/db/data | none | data-loader.js:5 |
| E32 | GET /api/db/roots-dict | none | data-loader.js:6 |
| E33 | GET /api/db/verses | session | datasets.js:134 |
| E34 | GET /api/db/roots-list | session | datasets.js:135 |
| E35 | GET /api/db/translations | session | datasets.js:137 |
| E36 | GET /api/db/root-translations/{lang} | none | i18n.js:536 |
| E37 | GET /api/db/locales | none | i18n.js:468 |
| E38 | GET /api/db/locale/{lang} | none | i18n.js:443 |
| E39 | GET /api/db/root/{root} | session | none |
| E40 | POST /api/db/root | admin | datasets.js:567 |
| E41 | PUT /api/db/verse/{id} | editor+ | datasets.js:499 |
| E42 | PUT /api/db/verse/{id}/roots | admin | datasets.js:495 |
| E43 | PUT /api/db/root/{root} | admin | datasets.js:504 |
| E44 | DELETE /api/db/root/{root} | admin | datasets.js:586 |
| E45 | PUT /api/db/locale/{lang} | admin | none |
| E46 | GET /api/db/overrides | admin (403) | none |
| E47 | POST /api/db/override | admin (403) | datasets.js:1215 |
| E48 | GET /api/sync/status | admin (403) | datasets.js:125 |
| E49 | GET /api/sync/backups | admin (403) | none |
| E50 | POST /api/sync/backup | admin (403) | datasets.js:1072 |
| E51 | POST /api/sync/scan | admin (403) | datasets.js:1106 |
| E52 | POST /api/sync/fix | admin (403) | datasets.js:1137 |
| E53 | POST /api/sync/notify | admin (403) | datasets.js:1150 |
| E54 | POST /api/sync/ai-key | admin (403) | datasets.js:1094 |
| E55 | POST /api/sync/ai-key-test | admin (403) | key-manager.js:53 |
| E56 | GET /api/sync/parser-status | admin (403) | datasets.js:1166 |

Not HTTP (desktop bridge, `ApiKeyBridge`, pywebview `js_api`; PLAN.md maps them to Tauri commands): `save_file`,
`stop_besmele`, `list_locales`, `save_lang_pref`, `check_update`, `do_update`, `create_backup`.

### 5.5 Hardening in v2 (deliberate deviations, from the code review)
- POST/PUT/DELETE with an `Origin` header whose host is not in the Host allow-list -> `403` (stops other
  web pages in a browser on the server PC from locking out logins or writing). Requests without `Origin` pass.
- POST/PUT/DELETE without a valid session and a body over 64 KB -> `413` before the body is read.
- `/api/db/data` and `/api/db/roots-dict` keep the gzip bytes in the cache next to the JSON.
- `GET /api/db/export` writes under `<data dir>/export/` and the legacy locale files live in
  `<data dir>/locales/`: the install folder (Program Files) is not writable.
- `POST /api/roots` with an empty object -> `400` (v1 deleted every root).
- Sync: a page URL suggested by the AI fallback must be https on the same site; pages are capped at 20 MB.
- Usernames from failed logins are written to `auth.log` with control characters escaped (no forged lines).
