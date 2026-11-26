# Fresh read-only fetch of the FOSSi license issue; same projection as the supervisor.
import datetime, hashlib, importlib.util, json, sys, urllib.request
spec = importlib.util.spec_from_file_location('sup', sys.argv[1]); sup = importlib.util.module_from_spec(spec); spec.loader.exec_module(sup)
P = sys.argv[2]
base = 'https://api.github.com/repos/fossi-foundation/skywater-pdk-libs-sky130_fd_sc_hd/issues/5'
got = {}
for name, suffix in [('issue', ''), ('comments', '/comments?per_page=100')]:
    req = urllib.request.Request(base + suffix, headers={'User-Agent': 'Droop acceptance preparation', 'Accept': 'application/vnd.github+json'})
    with urllib.request.urlopen(req, timeout=30) as r:
        assert r.status == 200 and r.headers.get('Link') is None
        data = r.read(1024 * 1024 + 1); assert len(data) <= 1024 * 1024
    got[name] = (data, json.loads(data))
at = datetime.datetime.now(datetime.timezone.utc).isoformat()
decisions = sup.upstream_decisions(got['issue'][1], got['comments'][1])
obs = {'at': at, 'issue_sha256': hashlib.sha256(got['issue'][0]).hexdigest(), 'comments_sha256': hashlib.sha256(got['comments'][0]).hexdigest(),
       'upstream_decisions_sha256': decisions, 'state': got['issue'][1]['state'],
       'comment_identities': [c['html_url'] for c in got['comments'][1]], 'issue': got['issue'][1], 'comments': got['comments'][1]}
data = json.dumps(obs, indent=2, sort_keys=True).encode() + b'\n'
open(P + '/upstream-observation.json', 'xb').write(data)
print(json.dumps({k: obs[k] for k in ('at', 'upstream_decisions_sha256', 'state', 'comment_identities')}), hashlib.sha256(data).hexdigest())
