export async function GET(request: Request) {
  const headers: Record<string, string> = {}
  const authorization = request.headers.get('authorization')
  if (authorization) {
    headers.authorization = authorization
  }
  let res: Response
  try {
    res = await fetch(process.env.API_URL + '/api/metrics', { headers: headers, cache: 'no-store' })
  } catch {
    return new Response('AeroStatus is not reachable right now.\n', { status: 503, headers: { 'content-type': 'text/plain; charset=utf-8' } })
  }
  const out = new Headers({ 'content-type': res.headers.get('content-type') || 'text/plain; charset=utf-8', 'cache-control': 'no-store' })
  const challenge = res.headers.get('www-authenticate')
  if (challenge) {
    out.set('www-authenticate', challenge)
  }
  return new Response(await res.text(), { status: res.status, headers: out })
}
