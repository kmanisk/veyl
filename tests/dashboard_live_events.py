#!/usr/bin/env python3
"""Actual HTTP SSE on the paired local dashboard, no real provider sends."""
import http.client
import json
import time
import unittest
from dashboard_event_replay import EventReplay

class LiveEvents(EventReplay):
    def open_stream(self,after="0",headers=None,limit=16,last=None,expected=200):
        connection=http.client.HTTPConnection("127.0.0.1",self.f.admin,timeout=4)
        self.addCleanup(connection.close)
        fields=dict(self.headers if headers is None else headers)
        if last is not None:
            fields["Last-Event-ID"]=last
        connection.request("GET",self.path+"/events/stream?goal_id="+self.goal+
            "&after="+after+"&limit="+str(limit),headers=fields)
        response=connection.getresponse()
        self.addCleanup(response.close)
        if expected!=200:
            self.assertEqual(response.status,expected,response.read())
            response.close();connection.close()
            return None,None
        self.assertEqual(response.status,200)
        self.assertEqual(response.headers["Content-Type"],"text/event-stream; charset=utf-8")
        self.assertEqual(response.headers["Cache-Control"],"no-store")
        return connection,response

    def frame(self,response):
        fields={}
        while True:
            line=response.readline(32769)
            self.assertLessEqual(len(line),32768)
            if not line:
                return None
            line=line.decode().rstrip("\r\n")
            if not line:
                if fields:
                    if "data" in fields:
                        fields["data"]=json.loads(fields["data"])
                    return fields
                continue
            if line.startswith(":"):
                continue
            key,value=line.split(":",1)
            fields[key]=value.lstrip(" ")

    def until(self,response,event):
        for _ in range(64):
            frame=self.frame(response)
            self.assertIsNotNone(frame,"Stream ended before "+event)
            if frame.get("event")==event:
                return frame
        self.fail("Missing stream event "+event)

    def test_live_replay_reconnect_logout_and_restart(self):
        self.open_stream(headers={},expected=401)
        self.open_stream(after="00",expected=400)
        self.open_stream(after="18446744073709551616",expected=400)
        self.open_stream(after="1",expected=409)
        self.open_stream(last="invalid",expected=400)
        self.open_stream(headers=dict(self.headers,**{"X-Forwarded-For":"127.0.0.1"}),expected=403)
        self.arm(self.goal,self.fixture.conv)
        connection,response=self.open_stream()
        initial=self.until(response,"browser_transition")
        self.assertEqual(initial["data"]["kind"],"enrolled")
        self.assertEqual(initial["data"]["sequence"],initial["id"])
        cursor=self.until(response,"cursor")["id"]
        start=time.monotonic()
        self.toggle("pause")
        paused=self.until(response,"browser_transition")
        self.assertEqual(paused["data"]["kind"],"paused")
        self.assertGreater(int(paused["id"]),int(cursor))
        self.assertLess(time.monotonic()-start,4.0,"watch did not wake before fallback")
        cursor=self.until(response,"cursor")["id"]
        response.close();connection.close()
        connection,response=self.open_stream(last=cursor)
        self.assertEqual(self.until(response,"cursor")["id"],cursor)
        self.toggle("resume")
        resumed=self.until(response,"browser_transition")
        self.assertEqual(resumed["data"]["kind"],"resumed")
        self.assertGreater(int(resumed["id"]),int(cursor))
        cursor=self.until(response,"cursor")["id"]
        self.assertEqual(self.f.request(self.f.admin,"POST","/api/dashboard/logout",{},
                                       **self.headers)[0],200)
        self.assertEqual(self.until(response,"end")["data"],{"reason":"revoked"})
        self.assertIsNone(self.frame(response))
        self.open_stream(expected=401)
        self.headers=self.f.pair()
        connection,response=self.open_stream(last=cursor)
        self.assertEqual(self.until(response,"cursor")["id"],cursor)
        self.fixture.f.f.stop(self.fixture.f.gateway)
        self.assertEqual(self.until(response,"end")["data"],{"reason":"shutdown"})
        self.assertIsNone(self.frame(response))
        self.fixture.f.gateway=self.fixture.f.f.start()
        self.fixture.f.session=self.fixture.f.f.connect()
        self.headers=self.f.pair()
        connection,response=self.open_stream(last=cursor)
        self.assertEqual(self.until(response,"cursor")["id"],cursor)
        self.toggle("pause")
        new=self.until(response,"browser_transition")
        self.assertEqual(new["data"]["kind"],"paused")
        self.assertGreater(int(new["id"]),int(cursor))

    def test_four_stream_limit_and_release_after_disconnect(self):
        self.arm(self.goal,self.fixture.conv)
        streams=[]
        for _ in range(4):
            connection,response=self.open_stream()
            self.assertEqual(self.until(response,"browser_transition")["data"]["goal"],self.goal)
            self.until(response,"cursor")
            streams.append((connection,response))
        self.open_stream(expected=503)
        connection,response=streams.pop()
        response.close();connection.close()
        deadline=time.monotonic()+8
        while time.monotonic()<deadline:
            con=http.client.HTTPConnection("127.0.0.1",self.f.admin,timeout=3)
            con.request("GET",self.path+"/events/stream?goal_id="+self.goal,
                        headers=self.headers)
            resp=con.getresponse()
            if resp.status==200:
                self.addCleanup(resp.close);self.addCleanup(con.close)
                self.assertEqual(self.until(resp,"browser_transition")["data"]["goal"],self.goal)
                break
            self.assertEqual(resp.status,503,resp.read())
            resp.close();con.close()
            time.sleep(.1)
        else:
            self.fail("Closed stream did not release its capacity")

    def test_history_gap_and_goal_filter(self):
        self.arm(self.goal,self.fixture.conv)
        for _ in range(65):
            self.toggle("pause");self.toggle("resume")
        connection,response=self.open_stream(limit=32)
        gap=self.until(response,"history_gap")
        self.assertGreater(int(gap["data"]["retained_from"]),1)
        sequences=[]
        for _ in range(4):
            for _ in range(32):
                row=self.until(response,"browser_transition")
                self.assertEqual(row["data"]["goal"],self.goal)
                sequences.append(int(row["id"]))
            cursor=self.until(response,"cursor")
        self.assertEqual(sequences,list(range(sequences[0],sequences[0]+128)))
        self.assertEqual(int(cursor["id"]),sequences[-1])
        self.assertFalse(cursor["data"]["has_more"])

if __name__=="__main__":
    unittest.main(defaultTest=[
        "LiveEvents.test_live_replay_reconnect_logout_and_restart",
        "LiveEvents.test_four_stream_limit_and_release_after_disconnect",
        "LiveEvents.test_history_gap_and_goal_filter"],verbosity=2)
