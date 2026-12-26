/**
 * Mirror of IngredientService.normalize on the backend. Kept in step so the UI can
 * tell, before saving, whether two typed names would collapse into one ingredient.
 * The server's unique index remains the authority; this only avoids showing the user
 * a duplicate chip they would then be surprised to see merged.
 */
export function normalizeIngredient(raw: string): string {
  return raw
    .trim()
    .replace(/\s+/g, ' ')
    .replace(/[.,;:!?]+$/, '')
    .trim()
    .toLowerCase()
}

/** Same cleanup, but preserving the capitalisation the user typed. */
export function cleanIngredientName(raw: string): string {
  return raw
    .trim()
    .replace(/\s+/g, ' ')
    .replace(/[.,;:!?]+$/, '')
    .trim()
}
