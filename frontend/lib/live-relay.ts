const STREAM_HEADERS = {
  'content-type': 'text/event-stream; charset=utf-8',
  'cache-control': 'no-cache, no-transform',
  'x-accel-buffering': 'no',
}

/** Passes a live stream from the backend on to the browser, and closes it when the browser leaves. */
export async function relayStream(url: string, headers: Record<string, string>, signal: AbortSignal): Promise<Response> {
  let upstream: Response
  try {
    upstream = await fetch(url, { headers: headers, signal: signal, cache: 'no-store' })
  } catch {
    return new Response(null, { status: 503 })
  }
  if (!upstream.ok || !upstream.body) {
    return new Response(null, { status: upstream.status })
  }
  return new Response(upstream.body, { headers: STREAM_HEADERS })
}
