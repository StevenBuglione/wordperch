"""A bounded timeline for a reader's private gateway."""
import json
import re
import time

EVENTS = re.compile(r"(?:diagnostics|app|glasses|ring|display|mic|assistant|realtime|gateway)\.[a-z][a-z0-9-]{0,38}")
IDENTIFIER = re.compile(r"[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}")
KEYS = set("client visibility online glasses book playing wpm screen turn wake speak chapter mode source duration bytes status "
           "action actions phase reason transport count accepted route connection muted paused ready code length "
           "phoneScreen glassesScreen page pages selected targetChapter readerChapter scene sentWpm gapP95 bridgeP95 nativeP95 displayWaitP95 gattP95 "
           "composeP95 encodeP95 writeP95 ackP95 wordPx codec protectedDataAvailable".split())
CODE = re.compile(r"[a-zA-Z0-9][a-zA-Z0-9+,_-]{0,79}")
THREE_DAYS = 3 * 24 * 60 * 60 * 1000


def setup(db, at):
    db.execute("""CREATE TABLE IF NOT EXISTS diagnostics (
        id TEXT PRIMARY KEY, run TEXT NOT NULL, at INTEGER NOT NULL, received INTEGER NOT NULL,
        version TEXT NOT NULL, event TEXT NOT NULL, data TEXT NOT NULL)""")
    db.execute("CREATE INDEX IF NOT EXISTS diagnostics_recent ON diagnostics(received DESC)")
    db.execute("DELETE FROM diagnostics WHERE received < ?", (at - THREE_DAYS,))


def write(database, events):
    if not isinstance(events,list) or not 1 <= len(events) <= 40:
        raise ValueError("Invalid diagnostic batch.")
    now = int(time.time() * 1000)
    rows = []
    for item in events:
        if not isinstance(item,dict):
            raise ValueError("Invalid diagnostic event.")
        identifier,run,version,event = (item.get(key) for key in ("id","run","version","event"))
        if not all(isinstance(value,str) for value in (identifier,run,version,event)):
            raise ValueError("Invalid diagnostic event.")
        if (not IDENTIFIER.fullmatch(identifier) or not (run == "gateway" or IDENTIFIER.fullmatch(run)) or
                not re.fullmatch(r"v?\d{1,4}(?:\.\d{1,4}){2}",version) or not EVENTS.fullmatch(event)):
            raise ValueError("Invalid diagnostic event.")
        data = item.get("data")
        at = item.get("at")
        if type(at) is not int or not isinstance(data,dict):
            raise ValueError("Invalid diagnostic event.")
        if at < now - THREE_DAYS:
            continue
        clean = {}
        for key,value in data.items():
            if key not in KEYS:
                continue
            if type(value) is bool or (type(value) is int and abs(value) < 100_000_000) or (isinstance(value,str) and CODE.fullmatch(value)):
                clean[key] = value
        rows.append((identifier,run,min(at,now),now,version,event,json.dumps(clean,separators=(",",":"))))
    with database() as db:
        setup(db,now)
        db.executemany("INSERT OR IGNORE INTO diagnostics VALUES(?,?,?,?,?,?,?)",rows)
        db.execute("DELETE FROM diagnostics WHERE rowid IN (SELECT rowid FROM diagnostics ORDER BY received DESC,rowid DESC LIMIT -1 OFFSET 20000)")


def read(database, query):
    now = int(time.time() * 1000)
    limit = max(1,min(500,int(query.get("limit",[100])[0])))
    after = max(now - THREE_DAYS,min(now,int(query.get("after",[now - THREE_DAYS])[0])))
    run = query.get("run",[""])[0]
    if run and run != "gateway" and not IDENTIFIER.fullmatch(run):
        raise ValueError("Invalid diagnostic run.")
    with database() as db:
        setup(db,now)
        filters,params = ("AND run = ?",[run]) if run else ("",[])
        records = db.execute("SELECT id,run,at,received,version,event,data FROM diagnostics WHERE at >= ? " + filters +
                             " ORDER BY at DESC,rowid DESC LIMIT ?",(after,*params,limit)).fetchall()
    return [{**dict(row),"data":json.loads(row["data"])} for row in reversed(records)]
