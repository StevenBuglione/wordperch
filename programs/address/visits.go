package main

import (
	"context"
	"crypto/tls"
	"encoding/binary"
	"encoding/json"
	"io"
	"net"
	"net/netip"
	"sync"
	"time"

	"tailscale.com/client/local"
	"tailscale.com/ipn"
	"tailscale.com/tailcfg"
)

const (
	greetsWithin   = 10 * time.Second
	quietFor       = time.Hour
	mostVisits     = 512
	mostFromOne    = 64
	serverIsAway   = "HTTP/1.1 503 Service Unavailable\r\nRetry-After: 5\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: 45\r\nConnection: close\r\n\r\nWordPerch is starting. Try again in a moment."
	unknownVisitor = `"internet"`
)

// visits passes each visitor's bytes to the server. It ends the encryption and says who is there; it never reads the
// requests themselves.
type visits struct {
	folder string
	local  *local.Client

	mu   sync.Mutex
	all  int
	from map[netip.Addr]int
}

func (v *visits) enter(who netip.Addr) bool {
	v.mu.Lock()
	defer v.mu.Unlock()
	if v.all >= mostVisits || v.from[who] >= mostFromOne {
		return false
	}
	if v.from == nil {
		v.from = map[netip.Addr]int{}
	}
	v.all++
	v.from[who]++
	return true
}

func (v *visits) leave(who netip.Addr) {
	v.mu.Lock()
	defer v.mu.Unlock()
	v.all--
	if v.from[who]--; v.from[who] == 0 {
		delete(v.from, who)
	}
}

func (v *visits) serve(listener net.Listener) {
	for {
		conn, err := listener.Accept()
		if err != nil {
			return
		}
		go v.visit(conn)
	}
}

// comesFrom tells a visitor from the internet, who arrives through Tailscale's Funnel, from a device in the tailnet.
func comesFrom(conn net.Conn) (netip.Addr, bool) {
	if secured, ok := conn.(*tls.Conn); ok {
		conn = secured.NetConn()
	}
	if funnel, ok := conn.(*ipn.FunnelConn); ok {
		return funnel.Src.Addr(), true
	}
	address, _ := netip.ParseAddrPort(conn.RemoteAddr().String())
	return address.Addr(), false
}

func (v *visits) visit(conn net.Conn) {
	defer conn.Close()
	from, isFunnel := comesFrom(conn)
	if !v.enter(from) {
		return
	}
	defer v.leave(from)
	ctx, cancel := context.WithTimeout(context.Background(), greetsWithin)
	defer cancel()
	if secured, ok := conn.(*tls.Conn); ok {
		if err := secured.HandshakeContext(ctx); err != nil {
			return
		}
	}
	visitor := []byte(unknownVisitor)
	if !isFunnel {
		visitor = v.introduce(ctx, conn.RemoteAddr().String())
	}
	server, err := reachSocket(v.folder, visitorSocket)
	if err != nil {
		conn.SetDeadline(time.Now().Add(greetsWithin))
		io.WriteString(conn, serverIsAway)
		return
	}
	defer server.Close()
	greeting := binary.BigEndian.AppendUint16(nil, uint16(len(visitor)))
	if _, err := server.Write(append(greeting, visitor...)); err != nil {
		return
	}
	pass(conn, server)
}

func (v *visits) introduce(ctx context.Context, address string) []byte {
	found, err := v.local.WhoIs(ctx, address)
	if err != nil || found.Node == nil {
		return []byte(unknownVisitor)
	}
	visitor, err := json.Marshal(map[string]device{"tailnet": known(found.Node, found.UserProfile)})
	if err != nil || len(visitor) > 4096 {
		return []byte(unknownVisitor)
	}
	return visitor
}

func known(node *tailcfg.Node, person *tailcfg.UserProfile) device {
	who := device{
		ID:     string(node.StableID),
		Name:   node.ComputedName,
		Tagged: node.IsTagged(),
		Shared: node.Hostinfo.Valid() && node.Hostinfo.ShareeNode() || !node.Sharer.IsZero(),
	}
	if person != nil && !who.Tagged {
		who.Owner = &owner{ID: int64(person.ID), Login: person.LoginName, Name: person.DisplayName}
	}
	return who
}

type halfCloser interface{ CloseWrite() error }

// pass copies both ways until both sides are done, or neither has said anything for a long time.
func pass(a, b net.Conn) {
	var both sync.WaitGroup
	copyOne := func(to, from net.Conn) {
		defer both.Done()
		buffer := make([]byte, 32<<10)
		for {
			from.SetReadDeadline(time.Now().Add(quietFor))
			count, err := from.Read(buffer)
			if count > 0 {
				to.SetWriteDeadline(time.Now().Add(time.Minute))
				if _, failed := to.Write(buffer[:count]); failed != nil {
					break
				}
				from.SetReadDeadline(time.Now().Add(quietFor))
				to.SetReadDeadline(time.Now().Add(quietFor))
			}
			if err == io.EOF {
				if half, ok := to.(halfCloser); ok {
					half.CloseWrite()
				}
				return
			}
			if err != nil {
				break
			}
		}
		a.Close()
		b.Close()
	}
	both.Add(2)
	go copyOne(a, b)
	go copyOne(b, a)
	both.Wait()
}
