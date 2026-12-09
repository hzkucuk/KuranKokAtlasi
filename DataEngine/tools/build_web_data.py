#!/usr/bin/env python3
"""quran.db -> web modu icin duz JSON dosyalari (sql.js ve 24 MB DB gerekmez).

Cikti (varsayilan Frontend/data/):
  data.json          {"nodes": [...]}            (WebDB.getFullData)
  roots.json         {root: {...}}               (WebDB.getFullRoots)
  locales.json       [locale_meta satirlari]     (WebDB.getLocales)
  locales/<kod>.json {meta:{...}, key: value...} (WebDB.getLocale)

Kullanim:
  python DataEngine/tools/build_web_data.py [--db DataEngine/quran.db] [--out Frontend/data]
"""
import argparse
import json
import os
import sqlite3

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))


def dump(path, obj):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, 'w', encoding='utf-8') as f:
        json.dump(obj, f, ensure_ascii=False, separators=(',', ':'))
    return os.path.getsize(path)


def parse_json(s):
    try:
        return json.loads(s)
    except Exception:
        return None


def build_data(con):
    vroots = {}
    for vid, root in con.execute("SELECT verse_id, root FROM verse_roots ORDER BY verse_id, position"):
        vroots.setdefault(vid, []).append(root)
    nodes = []
    cur = con.execute(
        "SELECT id, surah, ayet, meal, dipnot, dipnot_parsed, mapping_data, tefsir_popup, audio "
        "FROM verses ORDER BY sure_no, ayet_no")
    for vid, surah, ayet, meal, dipnot, dp, md, tp, audio in cur:
        node = {'id': vid, 'surah': surah or '', 'text': ayet, 'translation': meal or ''}
        node['roots'] = vroots.get(vid) or None
        if dipnot:
            node['dipnot'] = dipnot
        for key, raw in (('dipnot_parsed', dp), ('mapping_data', md), ('tefsir_popup', tp)):
            if raw:
                val = parse_json(raw)
                if val is not None:
                    node[key] = val
        if audio:
            node['audio'] = audio
        nodes.append(node)
    return {'nodes': nodes}


def build_roots(con):
    derived = {}
    for root, word, meaning in con.execute("SELECT root, word, meaning_tr FROM derived_words"):
        derived.setdefault(root, []).append({'word': word, 'meaning': meaning})
    ayahs = {}
    for root, vid in con.execute("SELECT root, verse_id FROM verse_roots ORDER BY verse_id"):
        ayahs.setdefault(root, []).append(vid)
    result = {}
    for root, meaning, meaning_ar, pron in con.execute(
            "SELECT root, meaning_tr, meaning_ar, pronunciation FROM roots ORDER BY root"):
        a = ayahs.get(root, [])
        result[root] = {
            'meaning': meaning,
            'meaning_ar': meaning_ar or '',
            'pronunciation': pron or '',
            'derived': derived.get(root, []),
            'ayahs': a,
            'count': len(a),
        }
    return result


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('--db', default=os.path.join(ROOT, 'DataEngine', 'quran.db'))
    ap.add_argument('--out', default=os.path.join(ROOT, 'Frontend', 'data'))
    args = ap.parse_args()

    con = sqlite3.connect('file:%s?mode=ro' % os.path.abspath(args.db).replace('\\', '/'), uri=True)
    con.row_factory = None
    sizes = {}
    sizes['data.json'] = dump(os.path.join(args.out, 'data.json'), build_data(con))
    sizes['roots.json'] = dump(os.path.join(args.out, 'roots.json'), build_roots(con))

    cur = con.execute("SELECT * FROM locale_meta ORDER BY lang")
    cols = [d[0] for d in cur.description]
    metas = [dict(zip(cols, r)) for r in cur.fetchall()]
    sizes['locales.json'] = dump(os.path.join(args.out, 'locales.json'), metas)

    for m in metas:
        code = m['lang']
        loc = {'meta': {
            'code': m['lang'], 'name': m['name'], 'nativeName': m['native_name'],
            'flag': m['flag'], 'direction': m['direction'], 'besmeleAudio': m['besmele_audio'],
        }}
        for k, v in con.execute("SELECT key, value FROM ui_translations WHERE lang=?", (code,)):
            loc[k] = v
        sizes['locales/%s.json' % code] = dump(os.path.join(args.out, 'locales', code + '.json'), loc)
    con.close()

    for name, size in sizes.items():
        print('%10d  %s' % (size, name))
    print('%10d  TOTAL' % sum(sizes.values()))


if __name__ == '__main__':
    main()
