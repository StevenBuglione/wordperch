import unittest
from uuid import uuid4
from perch_link import PerchLink


class LinkTest(unittest.TestCase):
    def test_sessions_replays_and_late_writes(self):
        now = [1.]
        link = PerchLink(lambda: now[0])
        host, other, peer = (str(uuid4()) for _ in range(3))
        def call(role, client, **body):
            return link.exchange(role, {"client":client, **body}, wait=0)
        self.assertEqual(call("peer", peer)[0],410)
        self.assertEqual(call("open",host)[0],200)
        self.assertEqual(call("open",other)[0],409)
        self.assertEqual(call("frame",other,revision=1,frame={"word":"wrong"})[0],403)
        call("frame",host,revision=2,frame={"word":"two"})
        call("frame",host,revision=1,frame={"word":"one"})
        self.assertEqual(call("peer",peer)[1]["frame"]["word"],"two")
        session = call("peer",peer)[1]["session"]
        self.assertNotEqual(session, host)
        tap = dict(session=session,shown=2,events=[dict(n=1,action="tap")])
        for _ in range(2): call("peer",peer,**tap)
        state = call("host",host)[1]
        self.assertTrue(state["attached"])
        self.assertEqual(state["shown"],2)
        self.assertEqual(state["events"],[{"id":1,"action":"tap","revision":2}])
        self.assertEqual(call("peer",other)[0],409)
        now[0] += 35
        self.assertEqual(call("peer",peer)[0],410)
        call("open",other)
        self.assertEqual(call("peer",peer,**tap)[1]["ack"],0)
        self.assertEqual(call("host",other)[1]["events"],[])
        call("close",other)
        self.assertEqual(call("peer",peer)[0],410)
