export async function GET(_request: Request, { params }: { params: Promise<{ token: string }> }) {
  const { token } = await params
  let res: Response
  try {
    res = await fetch(process.env.API_URL + '/api/calendar/' + encodeURIComponent(token), { cache: 'no-store' })
  } catch {
    return new Response('AeroStatus is not reachable right now.\n', { status: 503, headers: { 'content-type': 'text/plain; charset=utf-8' } })
  }
  if (!res.ok) {
    return new Response('Not found\n', { status: 404, headers: { 'content-type': 'text/plain; charset=utf-8', 'cache-control': 'no-store' } })
  }
  return new Response(await res.text(), {
    status: 200,
    headers: {
      'content-type': 'text/calendar; charset=utf-8',
      'content-disposition': 'inline; filename="maintenance.ics"',
      'cache-control': 'no-store',
      'x-robots-tag': 'noindex',
    },
  })
}
