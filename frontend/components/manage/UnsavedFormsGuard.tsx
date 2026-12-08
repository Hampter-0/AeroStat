'use client'

import { useUnsavedFormsGuard } from '@/lib/use-unsaved-guard'

export default function UnsavedFormsGuard() {
  useUnsavedFormsGuard()
  return null
}
