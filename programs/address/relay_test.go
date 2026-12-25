package main

import (
	"bufio"
	"crypto/tls"
	"encoding/json"
	"fmt"
	"io"
	"net"
	"net/http"
	"net/http/httptest"
	"sync"
	"testing"

	"go4.org/mem"
	"tailscale.com/derp"
	"tailscale.com/net/stun/stuntest"
	"tailscale.com/tailcfg"
	"tailscale.com/types/key"
	"tailscale.com/types/nettype"
)

// relay is the least a Tailscale relay has to do for two devices to find each other. The library's own needs modules
// that nothing else here does.
type relay struct {
	own  key.NodePrivate
	mu   sync.Mutex
	here map[key.NodePublic]*relayed
}

type relayed struct {
	mu  sync.Mutex
	out *bufio.Writer
}

func (r *relayed) send(kind derp.FrameType, body []byte) {
	r.mu.Lock()
	defer r.mu.Unlock()
	derp.WriteFrame(r.out, kind, body)
	r.out.Flush()
}

func (r *relay) ServeHTTP(w http.ResponseWriter, req *http.Request) {
	if req.URL.Path != "/derp" {
		w.WriteHeader(http.StatusOK)
		return
	}
	conn, both, err := w.(http.Hijacker).Hijack()
	if err != nil {
		return
	}
	defer conn.Close()
	if req.Header.Get(derp.FastStartHeader) != "1" {
		fmt.Fprintf(both, "HTTP/1.1 101 Switching Protocols\r\nUpgrade: DERP\r\nConnection: Upgrade\r\nDerp-Version: %d\r\nDerp-Public-Key: %s\r\n\r\n",
			derp.ProtocolVersion, r.own.Public().UntypedHexString())
	}
	guest := &relayed{out: both.Writer}
	guest.send(derp.FrameServerKey, r.own.Public().AppendTo([]byte(derp.Magic)))
	kind, body, err := frame(both.Reader)
	if err != nil || kind != derp.FrameClientInfo || len(body) < 32 {
		return
	}
	who := key.NodePublicFromRaw32(mem.B(body[:32]))
	info, _ := json.Marshal(derp.ServerInfo{Version: derp.ProtocolVersion})
	guest.send(derp.FrameServerInfo, r.own.SealTo(who, info))
	r.mu.Lock()
	r.here[who] = guest
	r.mu.Unlock()
	for {
		kind, body, err := frame(both.Reader)
		switch {
		case err != nil:
			return
		case kind == derp.FramePing:
			guest.send(derp.FramePong, body)
		case kind == derp.FrameSendPacket && len(body) > 32:
			r.mu.Lock()
			to := r.here[key.NodePublicFromRaw32(mem.B(body[:32]))]
			r.mu.Unlock()
			if to != nil {
				to.send(derp.FrameRecvPacket, append(who.AppendTo(nil), body[32:]...))
			}
		}
	}
}

func frame(from *bufio.Reader) (derp.FrameType, []byte, error) {
	kind, length, err := derp.ReadFrameHeader(from)
	if err != nil {
		return 0, nil, err
	}
	body := make([]byte, length)
	_, err = io.ReadFull(from, body)
	return kind, body, err
}

func relays(t *testing.T) *tailcfg.DERPMap {
	server := httptest.NewUnstartedServer(&relay{own: key.NewNode(), here: map[key.NodePublic]*relayed{}})
	server.Config.TLSNextProto = map[string]func(*http.Server, *tls.Conn, http.Handler){}
	server.StartTLS()
	t.Cleanup(func() { server.CloseClientConnections(); server.Close() })
	names, stops := stuntest.ServeWithPacketListener(t, nettype.Std{})
	t.Cleanup(stops)
	return &tailcfg.DERPMap{Regions: map[tailcfg.DERPRegionID]*tailcfg.DERPRegion{1: {
		RegionID: 1, RegionCode: "test", Nodes: []*tailcfg.DERPNode{{
			Name: "t1", RegionID: 1, HostName: "127.0.0.1", IPv4: "127.0.0.1", IPv6: "none", STUNTestIP: "127.0.0.1",
			STUNPort: names.Port, DERPPort: server.Listener.Addr().(*net.TCPAddr).Port, InsecureForTests: true,
		}},
	}}}
}
