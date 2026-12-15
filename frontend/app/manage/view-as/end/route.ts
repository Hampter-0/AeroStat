import { NextResponse, type NextRequest } from 'next/server'
import { ADMIN_COOKIE, SESSION_COOKIE } from '@/lib/manage'

export async function GET(request: NextRequest) {
  const admin = request.cookies.get(ADMIN_COOKIE)
  let target = '/manage/login'
  if (admin) {
    target = '/manage/users'
  }
  const response = new NextResponse(null, { status: 307, headers: { location: target } })
  if (admin) {
    response.cookies.set(SESSION_COOKIE, admin.value, {
      httpOnly: true,
      sameSite: 'lax',
      secure: request.headers.get('x-forwarded-proto') === 'https',
      path: '/',
      maxAge: 60 * 60 * 24 * 30,
    })
    response.cookies.delete(ADMIN_COOKIE)
  }
  return response
}
