package handlers

import (
	"crypto/aes"
	"crypto/cipher"
	"crypto/rand"
	"encoding/base64"
	"encoding/json"
	"fmt"
	"io"
	"log"
	"net/http"
	"os"
	"time"

	"github.com/RoastBeefer00/carrot-firebase-server/db"
	"github.com/RoastBeefer00/carrot-firebase-server/services"
	"github.com/labstack/echo/v4"
	"golang.org/x/oauth2"
	"google.golang.org/grpc/codes"
	"google.golang.org/grpc/status"
)

func secureCookies() bool {
	return os.Getenv("INSECURE_COOKIES") != "true"
}

// Configuration (Loaded from .env)
var (
	GoogleClientID      string
	GoogleClientSecret  string
	RedirectURL         string
	EncryptionKeyBase64 string

	OauthConfig *oauth2.Config

	// Cookie Names
	oauthStateCookieName = "oauthstate"
)

// HandleLogin initiates the Google OAuth 2.0 flow.
func HandleLogin(c echo.Context) error {
	// 1. Generate a random state parameter
	state, err := generateRandomString(32) // Use a sufficiently long random string
	if err != nil {
		log.Printf("Error generating state: %v", err)
		return echo.NewHTTPError(
			http.StatusInternalServerError,
			"Failed to generate state parameter",
		)
	}

	// 2. Store the state parameter in a temporary cookie
	stateCookie := &http.Cookie{
		Name:     oauthStateCookieName,
		Value:    state,
		Path:     "/oauth2/callback",              // Restrict cookie path to the callback URL
		Expires:  time.Now().Add(5 * time.Minute), // State cookie should be short-lived
		HttpOnly: true,                            // Prevent client-side JavaScript access
		Secure:   secureCookies(),
		SameSite: http.SameSiteLaxMode, // Recommended for CSRF protection
	}
	c.SetCookie(stateCookie)
	log.Printf("Set state cookie: %s", state)

	// 3. Construct the Google OAuth authorization URL and redirect the user
	authURL := OauthConfig.AuthCodeURL(state)
	return c.Redirect(http.StatusTemporaryRedirect, authURL)
}

// handleOAuth2Callback handles the redirect from Google after authentication.
func HandleOAuth2Callback(c echo.Context) error {
	// 1. Get the state parameter from the query string
	queryState := c.QueryParam("state")
	if queryState == "" {
		log.Println("Error: State parameter missing in callback")
		return echo.NewHTTPError(http.StatusBadRequest, "State parameter missing in callback")
	}

	// 2. Get the state cookie
	stateCookie, err := c.Cookie(oauthStateCookieName)
	if err != nil {
		if err == http.ErrNoCookie {
			log.Println("Error: State cookie not found")
			return echo.NewHTTPError(http.StatusBadRequest, "State cookie not found")
		}
		log.Printf("Error reading state cookie: %v", err)
		return echo.NewHTTPError(http.StatusInternalServerError, "Error reading state cookie")
	}

	// 3. Validate the state parameter: compare query string state with cookie state
	if queryState != stateCookie.Value {
		log.Printf(
			"Error: Invalid state parameter. Query: %s, Cookie: %s",
			queryState,
			stateCookie.Value,
		)
		return echo.NewHTTPError(http.StatusUnauthorized, "Invalid state parameter")
	}
	log.Printf("State validated successfully. Query: %s, Cookie: %s", queryState, stateCookie.Value)

	// 4. Remove the temporary state cookie
	deleteStateCookie := &http.Cookie{
		Name:     oauthStateCookieName,
		Value:    "", // Clear the value
		Path:     "/oauth2/callback",
		Expires:  time.Unix(0, 0), // Set expiry to the past to delete it
		HttpOnly: true,
		Secure:   secureCookies(),
	}
	c.SetCookie(deleteStateCookie)
	log.Println("State cookie removed.")

	// 5. Get the authorization code from the query string
	code := c.QueryParam("code")
	if code == "" {
		log.Println("Error: Code parameter missing in callback")
		return echo.NewHTTPError(http.StatusBadRequest, "Code parameter missing in callback")
	}

	// 6. Exchange the authorization code for tokens
	token, err := OauthConfig.Exchange(c.Request().Context(), code)
	if err != nil {
		log.Printf("Error exchanging code: %v", err)
		return echo.NewHTTPError(
			http.StatusInternalServerError,
			"Failed to exchange code for token",
		)
	}
	log.Println("Successfully exchanged code for token.")

	// 7. Fetch user information using the access token
	// We'll use the standard OpenID Connect UserInfo endpoint
	userInfoURL := "https://www.googleapis.com/oauth2/v3/userinfo"
	client := OauthConfig.Client(c.Request().Context(), token) // Client with access token
	resp, err := client.Get(userInfoURL)
	if err != nil {
		log.Printf("Failed to fetch user info: %v", err)
		return echo.NewHTTPError(http.StatusInternalServerError, "Failed to fetch user info")
	}
	defer resp.Body.Close()

	if resp.StatusCode != http.StatusOK {
		bodyBytes, _ := io.ReadAll(resp.Body)
		log.Printf(
			"Error fetching user info: status %d, body: %s",
			resp.StatusCode,
			string(bodyBytes),
		)
		return echo.NewHTTPError(
			http.StatusInternalServerError,
			fmt.Sprintf("Failed to fetch user info: status %d", resp.StatusCode),
		)
	}

	var userInfo map[string]interface{}
	if err := json.NewDecoder(resp.Body).Decode(&userInfo); err != nil {
		log.Printf("Error decoding user info: %v", err)
		return echo.NewHTTPError(http.StatusInternalServerError, "Failed to decode user info")
	}

	// Extract the unique user ID (the 'sub' claim)
	userID, ok := userInfo["sub"].(string)
	if !ok || userID == "" {
		log.Printf("Error: 'sub' claim missing or not a string in user info: %+v", userInfo)
		return echo.NewHTTPError(http.StatusInternalServerError, "User ID not found in user info")
	}
	// Extract the unique user name (the 'name' claim)
	userName, ok := userInfo["name"].(string)
	if !ok || userName == "" {
		log.Printf("Error: 'name' claim missing or not a string in user info: %+v", userInfo)
		return echo.NewHTTPError(http.StatusInternalServerError, "User name not found in user info")
	}
	// Extract the unique user email (the 'email' claim)
	userEmail, ok := userInfo["email"].(string)
	if !ok || userEmail == "" {
		log.Printf("Error: 'email' claim missing or not a string in user info: %+v", userEmail)
		return echo.NewHTTPError(
			http.StatusInternalServerError,
			"User email not found in user info",
		)
	}
	log.Printf("Successfully fetched user info for user ID: %s", userID)

	dbUser := services.User{
		Email:       userEmail,
		Uid:         userID,
		DisplayName: userName,
	}

	if err := ensureUser(c, dbUser); err != nil {
		return err
	}

	// 8. Encrypt the user ID and store it in a new, persistent cookie
	if err := setUserIDCookie(c, userID); err != nil {
		return err
	}

	// 9. Redirect the user to a protected page (e.g., profile)
	return c.Redirect(http.StatusFound, "/")
}

// HandleDevLogin signs in as a local user without going through Google. main.go
// only registers it when db.DevSandbox() is true.
func HandleDevLogin(c echo.Context) error {
	email := os.Getenv("DEV_LOGIN_EMAIL")
	if email == "" {
		email = "dev@example.com"
	}
	user := services.User{Email: email, Uid: "dev-" + email, DisplayName: "Dev User"}

	if err := ensureUser(c, user); err != nil {
		return err
	}
	if err := setUserIDCookie(c, user.Uid); err != nil {
		return err
	}
	return c.Redirect(http.StatusFound, "/")
}

// ensureUser creates the user's document the first time they sign in. Only a
// missing document means a new user: after any other failure to read it, writing
// one would erase their plan and favorites.
func ensureUser(c echo.Context, user services.User) error {
	_, err := db.GetStateFromId(user.Uid, c)
	if err == nil {
		return nil
	}
	if !isMissing(err) {
		log.Printf("Error fetching user state from database: %v", err)
		return echo.NewHTTPError(http.StatusInternalServerError, "Error: Unable to read state")
	}

	log.Printf("User %s with email %s does not exist in database... adding", user.DisplayName, user.Email)
	state := services.State{User: user, Recipes: []services.Recipe{}}
	if err := db.UpdateState(state, c); err != nil {
		log.Printf("Error: Unable to update state: %v", err)
		return echo.NewHTTPError(http.StatusInternalServerError, "Error: Unable to update state")
	}
	return nil
}

// isMissing reports whether a read failed because the document doesn't exist.
func isMissing(err error) bool {
	return status.Code(err) == codes.NotFound
}

// setUserIDCookie encrypts the user ID and stores it in the session cookie.
func setUserIDCookie(c echo.Context, userID string) error {
	encryptedUserID, err := encryptUserID(userID, db.EncryptionKey)
	if err != nil {
		log.Printf("Error encrypting user ID: %v", err)
		return echo.NewHTTPError(http.StatusInternalServerError, "Failed to encrypt user ID")
	}
	log.Println("User ID encrypted successfully.")

	userIDCookie := &http.Cookie{
		Name: db.UserIDCookieName,
		Value: base64.URLEncoding.EncodeToString(
			encryptedUserID,
		), // Base64 encode for cookie safety
		Path:     "/",                                // Accessible across the site
		Expires:  time.Now().Add(7 * 24 * time.Hour), // Example: Valid for 7 days
		HttpOnly: true,
		Secure:   secureCookies(),
		SameSite: http.SameSiteLaxMode,
	}
	c.SetCookie(userIDCookie)
	log.Println("Encrypted user ID cookie set.")
	return nil
}

// generateRandomString generates a URL-safe random string.
func generateRandomString(n int) (string, error) {
	bytes := make([]byte, n)
	if _, err := io.ReadFull(rand.Reader, bytes); err != nil {
		return "", err
	}
	return base64.URLEncoding.EncodeToString(bytes), nil
}

// encryptUserID encrypts the user ID using AES-GCM.
// Returns the encrypted data (nonce + ciphertext + tag) concatenated.
func encryptUserID(userID string, key []byte) ([]byte, error) {
	plaintext := []byte(userID)

	block, err := aes.NewCipher(key)
	if err != nil {
		return nil, fmt.Errorf("could not create AES cipher: %w", err)
	}

	gcm, err := cipher.NewGCM(block)
	if err != nil {
		return nil, fmt.Errorf("could not create GCM: %w", err)
	}

	nonce := make([]byte, gcm.NonceSize())
	if _, err := io.ReadFull(rand.Reader, nonce); err != nil {
		return nil, fmt.Errorf("could not generate nonce: %w", err)
	}

	// Seal encrypts and authenticates plaintext.
	// It appends the tag to the ciphertext.
	ciphertext := gcm.Seal(nil, nonce, plaintext, nil)

	// Concatenate nonce and ciphertext for storage
	encryptedData := append(nonce, ciphertext...)

	return encryptedData, nil
}
