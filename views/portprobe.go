package views

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"

	"github.com/RoastBeefer00/carrot-firebase-server/services"
	"github.com/a-h/templ"
)

// probe is a view and its data, for comparing the Rust templates with these.
type probe struct {
	View      string
	Shell     ShellData
	Week      string // the Monday shown
	Today     string
	Recipes   []services.Recipe
	Favorites []services.Recipe
	List      string
	Selected  int // index into the shown list, or -1
	Detail    bool
	Lines     []string // ingredient lines for the grocery list
	Meals     int
	Recipe    services.Recipe
	Full      bool // wrap in the whole document
}

// RenderView renders the view described by the JSON input to HTML.
func RenderView(input string) (string, error) {
	var p probe
	// One message for any bad input, since the two JSON parsers word theirs apart.
	if err := json.Unmarshal([]byte(input), &p); err != nil {
		return "", errors.New("bad input")
	}
	start, _ := services.ParseDay(p.Week)
	today, _ := services.ParseDay(p.Today)
	week := Week{Start: start, Today: today}
	items := services.CombineIngredients(p.Lines)

	var view templ.Component
	switch p.View {
	case "plan":
		view = PlanPage(p.Shell, PlanData{Recipes: p.Recipes, Week: week})
	case "recipes":
		d := RecipesData{List: p.List, Meals: p.Recipes, Favorites: p.Favorites, Week: week, Detail: p.Detail}
		if shown := d.Shown(); p.Selected >= 0 && p.Selected < len(shown) {
			d.Selected = &shown[p.Selected]
		}
		view = RecipesPage(p.Shell, d)
	case "groceries":
		view = GroceriesPage(p.Shell, items, p.Meals)
	case "drawer":
		view = GroceryDrawer(items, p.Meals)
	case "admin":
		view = AdminPage(p.Shell)
	case "adminPanel":
		view = Admin()
	case "recipeForm":
		view = AddRecipeForm(p.Recipe)
	case "typeahead":
		view = TypeaheadList(p.Recipes)
	case "spinner":
		view = LoadingSpinner(p.List)
	default:
		return "", fmt.Errorf("unknown view %q", p.View)
	}
	if p.Full {
		view = Index(view)
	}
	var b bytes.Buffer
	err := view.Render(context.Background(), &b)
	return b.String(), err
}
