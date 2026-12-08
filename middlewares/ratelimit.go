package middlewares

import (
	"net"
	"net/http"
	"strings"
)

// ClientAddress identifies a visitor for rate limiting: the last address in
// X-Forwarded-For, which the proxy in front of the app added itself, or else the
// connection's address. Anything earlier in the header is whatever the visitor
// sent, and trusting it let them pick a new identity for every request.
func ClientAddress(r *http.Request) string {
	if lines := r.Header.Values("X-Forwarded-For"); len(lines) > 0 {
		last := lines[len(lines)-1]
		if address := strings.TrimSpace(last[strings.LastIndex(last, ",")+1:]); address != "" {
			return address
		}
	}
	host, _, err := net.SplitHostPort(r.RemoteAddr)
	if err != nil {
		return r.RemoteAddr
	}
	return host
}
