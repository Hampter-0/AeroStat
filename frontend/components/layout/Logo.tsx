'use client'

import { usePageBase } from '@/components/PageBase'

export default function Logo({ size }: { size?: number }) {
  const base = usePageBase()
  let finalSize = size
  if (finalSize === undefined) {
    finalSize = 30
  }
  return <img src={base + '/branding/logo'} alt="" width={finalSize} height={finalSize} style={{ objectFit: 'contain' }} />
}
