"""Deliver an opted-in reader's reply to a waiting iOS background download."""
from dataclasses import dataclass, field
from ipaddress import ip_address, ip_network
from secrets import token_urlsafe
from threading import Condition
from time import monotonic

from live_voice import VoiceError


def device_scope(peer, forwarded):
    # The loopback reverse proxy sets this address. A shared public NAT is
    # insufficient to identify the same phone in two different applications.
    try:
        address = ip_address(peer)
        if address.is_loopback and forwarded:
            address = ip_address(forwarded.split(",")[-1].strip())
        if address in ip_network("100.64.0.0/10") or address in ip_network("fd7a:115c:a1e0::/48"):
            return str(address)
    except ValueError:
        pass
    return None


@dataclass
class Receiver:
    scope: str
    seen: float
    diagnostics: bool=False
    waiting: bool = False
    queue: list = field(default_factory=list)


@dataclass
class Delivery:
    receiver: str
    expires: float
    status: str = "queued"
    request: str = ""
    route: str = ""


class VoiceReceivers:
    def __init__(self):
        self.changed = Condition()
        self.receivers = {}
        self.deliveries = {}

    def clean(self):
        now = monotonic()
        for ticket in [k for k, job in self.deliveries.items() if job.expires <= now]:
            del self.deliveries[ticket]
        for token in [k for k, r in self.receivers.items() if now-r.seen > 600]:
            self.stop(token)

    def start(self, scope, diagnostics=False):
        if not scope:
            raise ValueError("Connect this iPhone to the gateway using Tailscale.")
        with self.changed:
            self.clean()
            for key in [k for k,r in self.receivers.items() if r.scope == scope]:
                self.stop(key)
            if len(self.receivers)>=16:
                raise VoiceError("Too many active voice listeners.")
            token=token_urlsafe(32)
            self.receivers[token]=Receiver(scope, monotonic(), diagnostics)
            return token

    def stop(self, token):
        with self.changed:
            self.receivers.pop(token,None)
            for job in self.deliveries.values():
                if job.receiver == token and job.status not in ("ended","failed"):
                    job.status="cancelled"
            self.changed.notify_all()

    def offer(self, scope, ticket):
        with self.changed:
            self.clean()
            for token, receiver in self.receivers.items():
                if receiver.scope == scope and receiver.waiting:
                    self.deliveries[ticket]=Delivery(token,monotonic()+125)
                    receiver.queue.append(ticket)
                    self.changed.notify_all()
                    return True
            return False

    def next(self, token, request, timeout=180):
        with self.changed:
            self.clean()
            receiver=self.receivers.get(token)
            if not receiver:
                return 410,None
            for ticket,job in self.deliveries.items():
                if job.receiver == token and job.request == request and job.status=="delivering":
                    return 200,ticket
            if receiver.waiting:
                return 409,None
            receiver.seen=monotonic()
            receiver.waiting=True
            try:
                end=monotonic()+timeout
                while token in self.receivers:
                    while receiver.queue:
                        ticket=receiver.queue.pop(0)
                        job=self.deliveries.get(ticket)
                        if job and job.status=="queued" and job.expires>monotonic():
                            job.request,job.status=request,"delivering"
                            return 200,ticket
                    remaining=end-monotonic()
                    if remaining<=0:return 204,None
                    self.changed.wait(remaining)
                return 410,None
            finally:
                receiver.waiting=False
                receiver.seen=monotonic()

    def diagnostic_receiver(self, token):
        with self.changed:
            receiver=self.receivers.get(token)
            return bool(receiver and receiver.diagnostics)

    def status(self, ticket, cancel=False):
        with self.changed:
            self.clean()
            job=self.deliveries.get(ticket)
            if not job:return {"state":"expired"}
            if cancel and job.status not in ("ended","failed"):
                job.status="cancelled"
            return {"state":job.status,"route":job.route}

    def report(self, token, request, state, route):
        if state not in ("ready","playing","ended","failed"):
            raise ValueError("Unknown audio state")
        with self.changed:
            self.clean()
            job=next((j for j in self.deliveries.values() if j.receiver==token and j.request==request),None)
            if not job or job.status in ("cancelled","ended","failed"):
                return {"state":job.status if job else "expired"}
            if state!="ready":job.status=state
            job.route=route if route in ("bluetooth","headphones","speaker","receiver","airplay","other") else ""
            return {"state":job.status,"route":job.route}

receivers=VoiceReceivers()
