# usage: python3 scripts/gpui/addtr.py <app dir> <json: {key: {lang: text}}>
import json, sys
app, data = sys.argv[1], json.loads(sys.argv[2])
langs = ['de','es','fr','it','ja','ko','nl','pl','pt-BR','pt-PT','ru','tr','zh-CN']
for c in langs:
    p = f'{app}/assets/i18n-gpui/{c}.json'
    d = json.load(open(p, encoding='utf-8'))
    for k, tr in data.items():
        d[k] = tr[c]
    open(p, 'w', encoding='utf-8').write(json.dumps(d, ensure_ascii=False, indent=2) + '\n')
