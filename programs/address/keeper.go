package main

import (
	"encoding/base64"
	"errors"
	"strings"
	"sync"

	"tailscale.com/ipn"
)

var errNotKept = errors.New("the server couldn't keep it")

// keeper holds the Tailscale sign-in in memory. Only the server writes it to the disk, sealed with its own key.
type keeper struct {
	mu     sync.Mutex
	values map[string]string
	behind map[string]bool
	failed bool
	link   *link
}

func newKeeper(l *link, state map[string]string) *keeper {
	k := &keeper{values: map[string]string{}, behind: map[string]bool{}, link: l}
	for name, value := range state {
		k.values[name] = value
	}
	return k
}

func (k *keeper) ReadState(id ipn.StateKey) ([]byte, error) {
	k.mu.Lock()
	defer k.mu.Unlock()
	value, found := k.values[string(id)]
	if !found {
		return nil, ipn.ErrStateNotExist
	}
	return base64.StdEncoding.DecodeString(value)
}

func (k *keeper) WriteState(id ipn.StateKey, value []byte) error {
	name := string(id)
	k.mu.Lock()
	if value == nil {
		delete(k.values, name)
	} else {
		k.values[name] = base64.StdEncoding.EncodeToString(value)
	}
	k.behind[name] = true
	k.mu.Unlock()
	return k.save(name)
}

// save hands one value to the server. While the server is away it stays marked as behind, and catchUp hands it over
// later: a server that is restarting must not end the sign-in.
func (k *keeper) save(name string) error {
	k.mu.Lock()
	value, found := k.values[name]
	k.behind[name] = false
	k.mu.Unlock()
	var kept *string
	if found {
		kept = &value
	}
	err := k.link.keep(name, kept)
	k.mu.Lock()
	defer k.mu.Unlock()
	if err != nil {
		k.behind[name] = true
	}
	switch {
	case errors.Is(err, errNotKept):
		k.failed = true
		return err
	case err == nil:
		k.failed = false
	}
	return nil
}

// catchUp makes what the server has kept the same as what this program holds.
func (k *keeper) catchUp(state map[string]string) {
	k.mu.Lock()
	var names []string
	for name, value := range k.values {
		if kept, found := state[name]; !found || kept != value {
			names = append(names, name)
		}
	}
	for name := range state {
		if _, found := k.values[name]; !found {
			names = append(names, name)
		}
	}
	k.mu.Unlock()
	for _, name := range names {
		k.save(name)
	}
}

func (k *keeper) isFailing() bool {
	k.mu.Lock()
	defer k.mu.Unlock()
	return k.failed
}

// hasSignIn tells a finished sign-in, which Tailscale's library keeps as a profile, from one nobody completed.
func (k *keeper) hasSignIn() bool {
	k.mu.Lock()
	defer k.mu.Unlock()
	for name := range k.values {
		if strings.HasPrefix(name, "profile-") {
			return true
		}
	}
	return false
}
