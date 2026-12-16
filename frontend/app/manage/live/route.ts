import { relayStream } from '@/lib/live-relay'
import { getSessionToken } from '@/lib/manage'

export const dynamic = 'force-dynamic'

export async function GET(request: Request) {
  const token = await getSessionToken()
  if (!token) {
    return new Response(null, { status: 401 })
  }
  return relayStream(process.env.API_URL + '/api/manage/live', { authorization: 'Bearer ' + token }, request.signal)
}
