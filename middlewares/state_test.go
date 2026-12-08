package middlewares

import "testing"

func TestZoneName(t *testing.T) {
	for cookie, want := range map[string]string{
		"America%2FChicago": "America/Chicago", // what dist/app.js writes
		"Etc%2FGMT%2B5":     "Etc/GMT+5",
		"America/Chicago":   "America/Chicago",
		"UTC":               "UTC",
		"bad%zz":            "",
		"":                  "",
	} {
		if got := zoneName(cookie); got != want {
			t.Errorf("zoneName(%q) = %q, want %q", cookie, got, want)
		}
	}
}
