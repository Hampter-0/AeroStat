import { manageFetch, ManageApiError } from '@/lib/manage'
import type { UpdaterState } from '@/lib/updater'

export const dynamic = 'force-dynamic'

/** How far a running update is, for the update screen. Answers 503 while the backend restarts. */
export async function GET() {
  const headers = { 'cache-control': 'no-store' }
  try {
    const updater = await manageFetch<UpdaterState>('/system/update')
    return Response.json({ phase: updater.phase }, { headers })
  } catch (error) {
    let status = 503
    if (error instanceof ManageApiError && (error.status === 401 || error.status === 403)) {
      status = error.status
    }
    return Response.json({ phase: null }, { status, headers })
  }
}
