import { relayStream } from '@/lib/live-relay'

export const dynamic = 'force-dynamic'

export async function GET(request: Request) {
  return relayStream(process.env.API_URL + '/api/live', {}, request.signal)
}
