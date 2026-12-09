import { NextResponse } from 'next/server'

export async function POST(_request: Request, { params }: { params: Promise<{ token: string }> }) {
  const { token } = await params
  try {
    await fetch(process.env.API_URL + '/api/unsubscribe/' + encodeURIComponent(token), {
      method: 'POST',
      cache: 'no-store',
    })
  } catch {
    return new NextResponse(null, { status: 503 })
  }
  return new NextResponse(null, { status: 204 })
}
