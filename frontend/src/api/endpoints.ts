import { api, queryString } from './client'
import type {
  BristolTypeInfo,
  Ingredient,
  IngredientUsage,
  RenameResult,
  SignupConfig,
  Insights,
  Meal,
  MealInput,
  StoolEntry,
  StoolEntryInput,
  SymptomEntry,
  SymptomEntryInput,
  SymptomTypeInfo,
  TimelineEvent,
  User,
} from './types'

export interface DateRangeParams {
  from?: string
  to?: string
}

export const authApi = {
  config: () => api.get<SignupConfig>('/api/config'),
  register: (username: string, password: string, inviteCode: string) =>
    api.post<User>('/api/auth/register', { username, password, inviteCode }),
  login: (username: string, password: string) =>
    api.post<User>('/api/auth/login', { username, password }),
  startDemo: (timeZone: string) => api.post<User>('/api/auth/demo', { timeZone }),
  logout: () => api.post<void>('/api/auth/logout'),
  me: () => api.get<User>('/api/auth/me'),
}

export const ingredientApi = {
  autocomplete: (q: string, limit = 8) =>
    api.get<Ingredient[]>(`/api/ingredients${queryString({ q, limit })}`),
  /** The whole vocabulary with usage counts, for the management page. */
  listAll: () => api.get<IngredientUsage[]>('/api/ingredients/all'),
  /** Creates an ingredient on its own. Idempotent: an existing one is returned. */
  create: (name: string) => api.post<Ingredient>('/api/ingredients', { name }),
  /** Renames, merging into an existing ingredient if the new name already exists. */
  rename: (id: string, name: string) =>
    api.patch<RenameResult>(`/api/ingredients/${id}`, { name }),
  remove: (id: string, force = false) =>
    api.delete<void>(`/api/ingredients/${id}${force ? '?force=true' : ''}`),
}

export const mealApi = {
  list: (range: DateRangeParams = {}) => api.get<Meal[]>(`/api/meals${queryString({ ...range })}`),
  get: (id: string) => api.get<Meal>(`/api/meals/${id}`),
  create: (input: MealInput) => api.post<Meal>('/api/meals', input),
  update: (id: string, input: MealInput) => api.put<Meal>(`/api/meals/${id}`, input),
  remove: (id: string) => api.delete<void>(`/api/meals/${id}`),
}

export const stoolApi = {
  scale: () => api.get<BristolTypeInfo[]>('/api/stool-entries/scale'),
  get: (id: string) => api.get<StoolEntry>(`/api/stool-entries/${id}`),
  list: (range: DateRangeParams = {}) =>
    api.get<StoolEntry[]>(`/api/stool-entries${queryString({ ...range })}`),
  create: (input: StoolEntryInput) => api.post<StoolEntry>('/api/stool-entries', input),
  update: (id: string, input: StoolEntryInput) =>
    api.put<StoolEntry>(`/api/stool-entries/${id}`, input),
  remove: (id: string) => api.delete<void>(`/api/stool-entries/${id}`),
}

export const symptomApi = {
  types: () => api.get<SymptomTypeInfo[]>('/api/symptom-entries/types'),
  get: (id: string) => api.get<SymptomEntry>(`/api/symptom-entries/${id}`),
  list: (range: DateRangeParams = {}) =>
    api.get<SymptomEntry[]>(`/api/symptom-entries${queryString({ ...range })}`),
  create: (input: SymptomEntryInput) => api.post<SymptomEntry>('/api/symptom-entries', input),
  update: (id: string, input: SymptomEntryInput) =>
    api.put<SymptomEntry>(`/api/symptom-entries/${id}`, input),
  remove: (id: string) => api.delete<void>(`/api/symptom-entries/${id}`),
}

export const diaryApi = {
  timeline: (range: DateRangeParams = {}) =>
    api.get<TimelineEvent[]>(`/api/timeline${queryString({ ...range })}`),
  insights: (range: DateRangeParams = {}) =>
    api.get<Insights>(`/api/insights${queryString({ ...range })}`),
  exportUrl: (format: 'csv' | 'pdf', range: DateRangeParams = {}) =>
    `/api/export/diary.${format}${queryString({
      ...range,
      timeZone: Intl.DateTimeFormat().resolvedOptions().timeZone,
    })}`,
}
