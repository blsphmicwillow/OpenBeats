# usage: python3 scripts/gpui/webtr.py <app dir> <missing.txt> — fills keys from the web locales; prints the rest.
import json, os, re, sys
ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), '..', '..'))
app, missing = sys.argv[1], [l.rstrip('\n') for l in open(sys.argv[2], encoding='utf-8') if l.strip()]
langs = ['de','es','fr','it','ja','ko','nl','pl','pt-BR','pt-PT','ru','tr','zh-CN']
web = {}
pat = re.compile(r"""^\s*(['"])(.*?)(?<!\\)\1\s*:\s*(['"`])(.*?)(?<!\\)\3,?\s*$""")
for c in langs:
    m = {}
    for line in open(os.path.join(ROOT, 'src/i18n/locales', f'{c}.ts'), encoding='utf-8'):
        g = pat.match(line)
        if g: m[g.group(2).replace("\\'", "'")] = g.group(4).replace("\\'", "'")
    web[c] = m
left = []
for c in langs:
    p = f'{app}/assets/i18n-gpui/{c}.json'
    d = json.load(open(p, encoding='utf-8'))
    for k in missing:
        if k in web[c]: d[k] = web[c][k]
    open(p, 'w', encoding='utf-8').write(json.dumps(d, ensure_ascii=False, indent=2) + '\n')
for k in missing:
    if not all(k in web[c] for c in langs): left.append(k)
print(json.dumps(left, ensure_ascii=False))
