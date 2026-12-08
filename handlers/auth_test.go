package handlers

import (
	"errors"
	"testing"

	"google.golang.org/grpc/codes"
	"google.golang.org/grpc/status"
)

func TestOnlyAMissingDocumentIsANewUser(t *testing.T) {
	if !isMissing(status.Error(codes.NotFound, "no document")) {
		t.Error("a missing document should count as a new user")
	}
	for _, err := range []error{
		status.Error(codes.Unavailable, "try later"),
		status.Error(codes.DeadlineExceeded, "slow"),
		status.Error(codes.PermissionDenied, "no"),
		errors.New("firestore: cannot set type"),
	} {
		if isMissing(err) {
			t.Errorf("%v should not count as a new user", err)
		}
	}
}
