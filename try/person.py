#!/usr/bin/env python3
"""What a person does with an install in a browser and with a key, and what they see meanwhile. Standard library only.

  person.py setup URL LINK STATE        creates the first user, a project, a provider key, keys, a limit, an invite, requests
  person.py counts DIR                  every table's rows in PostgreSQL and ClickHouse, as JSON
  person.py still URL STATE             whether the session, the password, the key, the limit and the logs are still there
  person.py watch URL STATE OUT SECONDS asks page, API and model API four times a second and writes what changed
  person.py update URL STATE            Update now, and follows the update to its end
"""
import http.cookiejar
import json
import re
import ssl
import subprocess
import sys
import time
import urllib.error
import urllib.request
import urllib.parse

TLS = ssl.create_default_context()
TLS.check_hostname = False
TLS.verify_mode = ssl.CERT_NONE
PASSWORD = "correct horse battery staple"


class Http:
    def __init__(self, url, cookies=None):
        self.url = url.rstrip("/")
        self.jar = http.cookiejar.CookieJar()
        self.cookies = cookies or {}
        self.open_ = urllib.request.build_opener(urllib.request.HTTPSHandler(context=TLS), urllib.request.HTTPCookieProcessor(self.jar))

    def ask(self, method, path, body=None, headers=None, timeout=30):
        h = {"origin": self.url, **(headers or {})}
        if self.cookies and "authorization" not in {k.lower() for k in h}:
            h["cookie"] = "; ".join(f"{k}={v}" for k, v in self.cookies.items())
        data = None if body is None else json.dumps(body).encode()
        if data:
            h["content-type"] = "application/json"
        r = urllib.request.Request(self.url + path, data=data, method=method, headers=h)
        try:
            with self.open_.open(r, timeout=timeout) as a:
                self.keep()
                return a.status, a.read().decode("utf-8", "replace")
        except urllib.error.HTTPError as e:
            return e.code, e.read().decode("utf-8", "replace")
        except Exception as e:  # noqa: BLE001
            return 0, f"{type(e).__name__}: {getattr(e, 'reason', e)}"

    def keep(self):
        for c in self.jar:
            self.cookies[c.name] = c.value

    def json(self, method, path, body=None, ok=(200, 201, 202, 204), headers=None):
        status, text = self.ask(method, path, body, headers)
        if status not in ok:
            raise SystemExit(f"FAIL {method} {path}: {status} {text[:600]}")
        return json.loads(text) if text else {}


def setup(url, link, state):
    web = Http(url)
    token = link.split("#token=")[1]
    web.json("POST", "/platform/v1/auth/setup", {"token": token, "email": "owner@example.com", "name": "Ada Lovelace", "password": PASSWORD, "org_name": "Northwind"})
    org = web.json("GET", "/platform/v1/auth/session")["memberships"][0]["org_id"]
    p = "/platform/v1"
    project = web.json("POST", f"{p}/orgs/{org}/projects", {"name": "Checkout"})["id"]
    base = f"{p}/orgs/{org}/projects/{project}"
    web.json("POST", f"{p}/orgs/{org}/credentials", {"provider": "openai", "name": "OpenAI", "secret": "sk-proj-example-not-a-real-key-000000000000"})
    offered = web.json("GET", f"{base}/models/offered?provider=openai&limit=50", ok=(200, 400, 404))
    model = "gpt-6-luna"
    names = re.findall(r'"(gpt-[a-z0-9.\-]+)"', json.dumps(offered))
    if names and model not in names:
        model = names[0]
    web.json("POST", f"{base}/models", {"provider": "openai", "model_id": model})
    keys = [web.json("POST", f"{base}/keys", {"name": f"key {i}", "access": "inference"}) for i in range(3)]
    status, text = web.ask("POST", f"{base}/limits", {"level": "project", "kind": "spend_budget", "period": "month", "amount": "250"})
    print("limit:", status, text[:200] if status >= 400 else "")
    status, text = web.ask("POST", f"{p}/orgs/{org}/invites", {"email": "grace@example.com", "role": "developer"})
    print("invite:", status, text[:200] if status >= 400 else "")
    seen = {}
    for i in range(20):
        status, text = web.ask("POST", "/v1/chat/completions", {"model": model, "messages": [{"role": "user", "content": f"Hello {i}"}]}, {"authorization": f"Bearer {keys[0]['secret']}"})
        seen[status] = seen.get(status, 0) + 1
    print("requests with a made-up provider key:", seen, text[:160].replace("\n", " "))
    json.dump({"cookies": web.cookies, "org": org, "project": project, "key": keys[0]["secret"], "model": model}, open(state, "w"))
    for _ in range(30):
        logs = web.json("GET", f"{base}/logs?limit=100")["data"]
        if len(logs) >= 20:
            break
        time.sleep(1)
    print("request logs:", len(logs))


def counts(folder):
    def run(*args):
        r = subprocess.run(["docker", "compose", *args], cwd=folder, capture_output=True, text=True, stdin=subprocess.DEVNULL)
        if r.returncode:
            return {"error": (r.stdout + r.stderr).strip()[-300:]}
        return r.stdout
    sql = "select table_name, (xpath('/row/c/text()', query_to_xml(format('select count(*) as c from %I.%I', table_schema, table_name), false, true, '')))[1]::text from information_schema.tables where table_schema='public' and table_type='BASE TABLE' order by 1"
    pg = run("exec", "-T", "postgres", "psql", "-U", "postgres", "-d", "kaeso", "-tAF=", "-c", sql)
    ch = run("exec", "-T", "clickhouse", "sh", "-c", 'clickhouse-client --user "$CLICKHOUSE_USER" --password "$CLICKHOUSE_PASSWORD" --database "$CLICKHOUSE_DB" --query "select name, total_rows from system.tables where database = currentDatabase() and total_rows is not null order by 1 format TSV"')
    out = {}
    if isinstance(pg, dict):
        out["pg"] = pg
    else:
        out["pg"] = {k: int(v) for k, v in (line.split("=") for line in pg.split("\n") if "=" in line)}
    out["ch"] = ch if isinstance(ch, dict) else {a: int(b) for a, b in (line.split("\t") for line in ch.split("\n") if "\t" in line)}
    print(json.dumps(out, sort_keys=True))


def still(url, state):
    s = json.load(open(state))
    web = Http(url, dict(s["cookies"]))
    base = f"/platform/v1/orgs/{s['org']}/projects/{s['project']}"
    code, text = web.ask("GET", "/platform/v1/auth/session")
    print("session:", code)
    fresh = Http(url)
    print("password:", fresh.ask("POST", "/platform/v1/auth/password", {"email": "owner@example.com", "password": PASSWORD})[0])
    use = web if code == 200 else fresh
    for what in ("keys", "limits", "models", "logs?limit=100"):
        c, t = use.ask("GET", f"{base}/{what}")
        print(f"{what}:", c, len(json.loads(t).get("data", [])) if c == 200 else t[:200])
    print("invites:", *(lambda c, t: (c, len(json.loads(t).get("data", [])) if c == 200 else t[:200]))(*use.ask("GET", f"/platform/v1/orgs/{s['org']}/invites?limit=100")))
    print("model list with the key:", web.ask("GET", "/v1/models", headers={"authorization": f"Bearer {s['key']}"})[0])
    c, t = web.ask("POST", "/v1/chat/completions", {"model": s["model"], "messages": [{"role": "user", "content": "After"}]}, {"authorization": f"Bearer {s['key']}"})
    print("a request (the made-up provider key is refused by the provider):", c, t[:160].replace("\n", " "))


def words(text):
    text = re.sub(r"(?s)<(script|style).*?</\1>", " ", text)
    title = re.search(r"(?s)<title>(.*?)</title>", text)
    body = re.sub(r"\s+", " ", re.sub(r"<[^>]+>", " ", text)).strip()
    return f"[{title.group(1).strip() if title else ''}] {body[:240]}"


def watch(url, state, out, seconds):
    s = json.load(open(state))
    web = Http(url, dict(s["cookies"]))
    last = {}
    start = time.time()
    with open(out, "w") as f:
        while time.time() - start < float(seconds):
            begun = time.time()
            for name, (path, headers) in {
                "page": ("/", {"accept": "text/html", "accept-language": "en"}),
                "api": ("/platform/v1/auth/session", {}),
                "models": ("/v1/models", {"authorization": f"Bearer {s['key']}"}),
            }.items():
                status, text = web.ask("GET", path, headers=headers, timeout=5)
                now = (status, (words(text) if name == "page" else text[:200].replace("\n", " ")) if status != 200 else "")
                if last.get(name) != now:
                    f.write(f"{time.time() - start:7.2f} {name:6} {now[0]} {now[1]}\n")
                    f.flush()
                    last[name] = now
            time.sleep(max(0, 0.25 - (time.time() - begun)))


def update(url, state):
    s = json.load(open(state))
    web = Http(url, dict(s["cookies"]))
    status, text = web.ask("POST", "/platform/v1/instance/updates/check", {})
    print("check:", status, text[:300] if status >= 400 else "")
    view = web.json("GET", "/platform/v1/instance/updates")
    print("before:", json.dumps({k: view.get(k) for k in ("current", "state", "updater", "check")})[:600])
    latest = view.get("latest") or {}
    version = latest.get("version") if isinstance(latest, dict) else latest
    if not version:
        return 1
    status, text = web.ask("POST", "/platform/v1/instance/updates/apply", {"version": version})
    print("apply", version, status, text[:400])
    if status >= 400:
        return 1
    start = time.time()
    last = None
    while time.time() - start < 1200:
        status, text = web.ask("GET", "/platform/v1/instance/updates", timeout=5)
        if status == 200:
            view = json.loads(text)
            jobs = web.ask("GET", "/platform/v1/instance/updates/jobs?limit=1", timeout=5)
            job = (json.loads(jobs[1]).get("data") or [None])[0] if jobs[0] == 200 else view.get("job")
            if job:
                now = (job["state"], job["step"], job.get("reason"), job.get("detail"))
                if now != last:
                    print(f"{time.time() - start:6.1f} s  {now}", flush=True)
                    last = now
                if job["state"] != "running":
                    return 0 if job["state"] == "succeeded" else 1
        time.sleep(0.5)
    print("no end after 20 minutes")
    return 1


if __name__ == "__main__":
    name, *args = sys.argv[1:]
    sys.exit({"setup": setup, "counts": counts, "still": still, "watch": watch, "update": update}[name](*args) or 0)
