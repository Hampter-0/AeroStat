import { relayStream } from '@/lib/live-relay'
import { pageHeaders } from '@/lib/page'

export const dynamic = 'force-dynamic'

export async function GET(request: Request) {
  return relayStream(process.env.API_URL + '/api/live', await pageHeaders(), request.signal)
}
