package services

import "github.com/sahilm/fuzzy"

// CombinedLines is the grocery list as text. GroceryItem has no exported fields,
// so the Rust port is compared with this instead of with CombineIngredients.
func CombinedLines(lines []string, multiplier float64) []string {
	items := CombineIngredients(lines)
	out := make([]string, len(items))
	for i, item := range items {
		out[i] = item.Format(multiplier)
	}
	return out
}

// FuzzyRank is the order the recipe search puts matching lines in, so the port
// of the search can be compared with the library the cache uses.
func FuzzyRank(query string, lines []string) []int {
	matches := fuzzy.Find(query, lines)
	out := make([]int, len(matches))
	for i, m := range matches {
		out[i] = m.Index
	}
	return out
}
