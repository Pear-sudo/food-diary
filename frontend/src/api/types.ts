export type MealType = 'BREAKFAST' | 'LUNCH' | 'DINNER' | 'SNACK' | 'DRINK'
export type BristolBand = 'CONSTIPATED' | 'NORMAL' | 'LOOSE'

export interface SignupConfig {
  /** False when the server lets anyone create an account. */
  inviteRequired: boolean
  /** True when the server offers a demo with sample data. */
  demo: boolean
}

export interface User {
  id: string
  username: string
  /** Only set for demo accounts, which are deleted at this time. */
  demoEndsAt?: string
}

export interface Ingredient {
  id: string
  name: string
  normalizedName: string
}

export interface MealIngredient {
  ingredient: Ingredient
  quantityNote: string | null
}

export interface Meal {
  id: string
  mealType: MealType
  eatenAt: string
  notes: string | null
  ingredients: MealIngredient[]
}

export interface MealInput {
  mealType: MealType
  eatenAt: string
  notes?: string | null
  ingredients: { name: string; quantityNote?: string | null }[]
}

/** A row of the ingredient management page: the ingredient plus how much history uses it. */
export interface IngredientUsage {
  id: string
  name: string
  normalizedName: string
  mealCount: number
  lastUsedAt: string | null
}

export interface RenameResult {
  ingredient: Ingredient
  /** Set when the rename merged this ingredient into an existing one. */
  mergedFrom: string | null
}

export interface BristolTypeInfo {
  type: number
  label: string
  description: string
  band: BristolBand
}

export interface StoolEntry {
  id: string
  occurredAt: string
  /** One type, or two in ascending order when it was in between or mixed. */
  bristolTypes: BristolTypeInfo[]
  urgency: number | null
  hadBlood: boolean
  notes: string | null
}

export interface StoolEntryInput {
  occurredAt: string
  /** One or two type numbers. */
  bristolTypes: number[]
  urgency?: number | null
  hadBlood: boolean
  notes?: string | null
}

export type SymptomTypeValue =
  | 'BLOATING'
  | 'ABDOMINAL_PAIN'
  | 'CRAMPING'
  | 'NAUSEA'
  | 'HEARTBURN'
  | 'GAS'
  | 'FATIGUE'
  | 'URGENCY'
  | 'OTHER'

export interface SymptomTypeInfo {
  value: SymptomTypeValue
  label: string
}

export interface SymptomEntry {
  id: string
  occurredAt: string
  symptomType: SymptomTypeValue
  label: string
  severity: number
  notes: string | null
}

export interface SymptomEntryInput {
  occurredAt: string
  symptomType: SymptomTypeValue
  severity: number
  notes?: string | null
}

export type TimelineEventKind = 'MEAL' | 'STOOL' | 'SYMPTOM'

export interface TimelineEvent {
  kind: TimelineEventKind
  /** When the user says it happened; the feed is ordered by this. */
  occurredAt: string
  /** When it was written down. Used to mark backfilled entries. */
  loggedAt: string
  meal?: Meal
  stool?: StoolEntry
  symptom?: SymptomEntry
}

export interface IngredientCorrelation {
  ingredientName: string
  mealCount: number
  followedByAbnormal: number
  ratePercent: number
  baselineRatePercent: number
  lift: number
}

export interface BristolDistributionBucket {
  bristolType: number
  label: string
  count: number
}

export interface Insights {
  mealsAnalysed: number
  stoolEntriesAnalysed: number
  baselineRatePercent: number
  minimumMealsForInclusion: number
  windowFromHours: number
  windowToHours: number
  correlations: IngredientCorrelation[]
  bristolDistribution: BristolDistributionBucket[]
}
