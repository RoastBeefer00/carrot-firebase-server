package middlewares

import (
	"net/http"
	"testing"
)

func TestClientAddressCannotBeChosenByTheVisitor(t *testing.T) {
	for want, header := range map[string][]string{
		"203.0.113.7":  {"1.2.3.4, 203.0.113.7"},
		"198.51.100.2": {"1.2.3.4", "5.6.7.8,198.51.100.2"},
		"192.0.2.1":    nil,
		"192.0.2.9":    {"192.0.2.9"},
	} {
		r := &http.Request{RemoteAddr: "192.0.2.1:5555", Header: http.Header{}}
		for _, line := range header {
			r.Header.Add("X-Forwarded-For", line)
		}
		r.Header.Set("X-Real-IP", "6.6.6.6")
		if got := ClientAddress(r); got != want {
			t.Errorf("ClientAddress(%q) = %q, want %q", header, got, want)
		}
	}
	r := &http.Request{RemoteAddr: "192.0.2.1:5555", Header: http.Header{"X-Forwarded-For": {"1.2.3.4, "}}}
	if got := ClientAddress(r); got != "192.0.2.1" {
		t.Errorf("an empty last entry gave %q", got)
	}
}
