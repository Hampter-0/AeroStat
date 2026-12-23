import { NextResponse } from 'next/server'

const SAFE_COOKIE = 'aerostatus_safe'
const COOKIE_OPTIONS = { path: '/manage', httpOnly: true, sameSite: 'lax' as const }

export async function GET(request: Request) {
  const url = new URL(request.url)
  const response = new NextResponse(null, { status: 307, headers: { location: '/manage/settings?tab=code' } })
  if (url.searchParams.get('off') === '1') {
    response.cookies.set(SAFE_COOKIE, '', { ...COOKIE_OPTIONS, maxAge: 0 })
  } else {
    response.cookies.set(SAFE_COOKIE, '1', COOKIE_OPTIONS)
  }
  return response
}
