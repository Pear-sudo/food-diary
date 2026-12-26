import { useQuery } from '@tanstack/react-query'
import { authApi } from '../api/endpoints'
import type { SignupConfig } from '../api/types'

/** Until the server answers: a code is needed and there is no demo, which are the defaults. */
export function useSiteConfig(): SignupConfig {
  const { data } = useQuery({
    queryKey: ['config'],
    queryFn: authApi.config,
    staleTime: Infinity,
  })
  return data ?? { inviteRequired: true, demo: false }
}
