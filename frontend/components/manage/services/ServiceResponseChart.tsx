'use client'

import ResponseChart from '@/components/status/ResponseChart'
import { serviceResponseTimes } from '@/app/manage/(panel)/services/actions'
import type { ResponseTimes } from '@/lib/types'

export default function ServiceResponseChart({ serviceId, initial, timezone }: { serviceId: string; initial: ResponseTimes; timezone: string }) {
  function load(range: string) {
    return serviceResponseTimes(serviceId, range)
  }

  return <ResponseChart initial={initial} services={[]} timezone={timezone} loader={load} />
}
