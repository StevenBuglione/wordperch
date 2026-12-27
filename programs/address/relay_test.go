package main

import (
	"crypto/tls"
	"net"
	"net/http"
	"net/http/httptest"
	"testing"

	"tailscale.com/net/stun/stuntest"
	"tailscale.com/tailcfg"
	"tailscale.com/types/nettype"
	"wordperch.dev/address/standin"
)

func relays(t *testing.T) *tailcfg.DERPMap {
	server := httptest.NewUnstartedServer(standin.NewRelay())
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
