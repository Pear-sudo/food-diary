import { useEffect } from 'react'

const SUFFIX = 'Food & Digestion Diary'

/**
 * Sets the document title per page. Browser history, tab switching and the iOS app
 * switcher all show it, so every page reading "Food & Digestion Diary" makes a
 * back-history list useless.
 */
export function usePageTitle(title?: string): void {
  useEffect(() => {
    document.title = title ? `${title} · ${SUFFIX}` : SUFFIX
  }, [title])
}
