import { NextResponse } from 'next/server';
import { forwardBackendRequest } from '@/lib/backendProxy';

export const dynamic = 'force-dynamic';

export function GET(request: Request) {
  const sessionId = new URL(request.url).searchParams.get('sid');
  if (!sessionId) {
    return NextResponse.json({ error: 'sid is required' }, { status: 400 });
  }

  return forwardBackendRequest(
    request,
    `/api/tunnels/${encodeURIComponent(sessionId)}/health`,
  );
}
