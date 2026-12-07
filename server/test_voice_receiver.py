import threading
import time
import unittest
from voice_receiver import VoiceReceivers,device_scope

class ReceiverTest(unittest.TestCase):
    def test_delivery_is_scoped_to_one_waiting_phone_and_verified_by_player(self):
        state=VoiceReceivers()
        phone=device_scope('127.0.0.1','100.64.0.2')
        self.assertIsNone(device_scope('127.0.0.1','192.168.1.1'))
        self.assertIsNone(device_scope('203.0.113.22','100.64.0.2'))
        receiver=state.start(phone)
        self.assertFalse(state.offer(phone,'no-listener'))
        result=[]
        t=threading.Thread(target=lambda:result.append(state.next(receiver,'request',2)))
        t.start()
        for _ in range(100):
            if state.receivers[receiver].waiting:break
            time.sleep(.005)
        self.assertFalse(state.offer('100.64.0.3','other'))
        self.assertTrue(state.offer(phone,'ticket'))
        t.join()
        self.assertEqual(result,[(200,'ticket')])
        self.assertEqual(state.next(receiver,'request',0),(200,'ticket'))
        self.assertEqual(state.report('wrong','request','ended','speaker')['state'],'expired')
        self.assertEqual(state.report(receiver,'request','ready','bluetooth')['state'],'delivering')
        self.assertEqual(state.report(receiver,'request','playing','bluetooth')['state'],'playing')
        self.assertEqual(state.status('ticket'),{'state':'playing','route':'bluetooth'})
        self.assertEqual(state.status('ticket',cancel=True)['state'],'cancelled')
        self.assertEqual(state.report(receiver,'request','ended','bluetooth')['state'],'cancelled')
        state.stop(receiver)
        self.assertEqual(state.next(receiver,'new',0),(410,None))
