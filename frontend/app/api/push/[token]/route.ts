import { NextResponse } from 'next/server'

const HEADERS = {
  'cache-control': 'no-store',
}

async function forward(request: Request, token: string) {
  const query = new URL(request.url).search
  let body = ''
  if (request.method === 'POST') {
    body = (await request.text()).slice(0, 262144)
  }
  let res: Response
  try {
    res = await fetch(process.env.API_URL + '/api/push/' + encodeURIComponent(token) + query, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: body,
      cache: 'no-store',
    })
  } catch {
    return NextResponse.json({ ok: false, message: 'AeroStatus is not reachable right now.' }, { status: 503, headers: HEADERS })
  }
  if (res.status === 404) {
    return NextResponse.json({ ok: false, message: 'Unknown push URL.' }, { status: 404, headers: HEADERS })
  }
  if (res.status === 400) {
    return NextResponse.json(await res.json(), { status: 400, headers: HEADERS })
  }
  if (!res.ok) {
    return NextResponse.json({ ok: false, message: 'The heartbeat could not be saved.' }, { status: 502, headers: HEADERS })
  }
  return NextResponse.json(await res.json(), { headers: HEADERS })
}

export async function GET(request: Request, { params }: { params: Promise<{ token: string }> }) {
  const { token } = await params
  return forward(request, token)
}

export async function POST(request: Request, { params }: { params: Promise<{ token: string }> }) {
  const { token } = await params
  return forward(request, token)
}
