import { useQuery } from '@tanstack/react-query'
import { authApi } from '../api/endpoints'

/** Assumes a code is needed until the server says otherwise, which is the default. */
export function useInviteRequired(): boolean {
  const { data } = useQuery({
    queryKey: ['config'],
    queryFn: authApi.config,
    staleTime: Infinity,
  })
  return data?.inviteRequired ?? true
}
