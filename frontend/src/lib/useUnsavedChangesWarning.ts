import { useEffect } from 'react'

/**
 * Warns before the tab is closed or reloaded with unsaved edits in a form.
 *
 * Only covers leaving the page entirely -- in-app navigation would need a data
 * router to intercept -- but a reload or an accidental close is the way this work
 * actually gets lost.
 */
export function useUnsavedChangesWarning(hasUnsavedChanges: boolean): void {
  useEffect(() => {
    if (!hasUnsavedChanges) return

    function handler(event: BeforeUnloadEvent) {
      event.preventDefault()
      // Browsers show their own wording; a non-empty returnValue is what triggers it.
      event.returnValue = ''
    }

    window.addEventListener('beforeunload', handler)
    return () => window.removeEventListener('beforeunload', handler)
  }, [hasUnsavedChanges])
}
