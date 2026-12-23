'use client'

import { useCallback, useSyncExternalStore } from 'react'
import { oldName } from './old-names'

const listeners = new Set<() => void>()

function subscribe(listener: () => void) {
  listeners.add(listener)
  window.addEventListener('storage', listener)
  return function () {
    listeners.delete(listener)
    window.removeEventListener('storage', listener)
  }
}

function serverSnapshot(): string {
  return ''
}

export function useStoredList(key: string): [string[], (next: string[]) => void] {
  const snapshot = useCallback(
    function () {
      let value = ''
      try {
        value = window.localStorage.getItem(key) ?? window.localStorage.getItem(oldName(key)) ?? ''
      } catch {
        value = ''
      }
      return value
    },
    [key],
  )
  const value = useSyncExternalStore(subscribe, snapshot, serverSnapshot)

  const save = useCallback(
    function (next: string[]) {
      try {
        window.localStorage.setItem(key, next.join('\n'))
      } catch {
        return
      }
      for (const listener of listeners) {
        listener()
      }
    },
    [key],
  )

  let list: string[] = []
  if (value !== '') {
    list = value.split('\n')
  }
  return [list, save]
}
