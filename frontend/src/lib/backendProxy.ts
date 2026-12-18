import { NextResponse } from 'next/server';

const noStoreHeaders = { 'Cache-Control': 'no-store' };

function backendUrl(path: string): string {
  const baseUrl = process.env.BACKEND_BASE_URL || 'https://app.tunly.online';
  return `${baseUrl.replace(/\/$/, '')}${path}`;
}

export async function forwardBackendRequest(
  request: Request,
  path: string,
  requireAdminKey = false,
): Promise<Response> {
  const headers = new Headers();
  const contentType = request.headers.get('content-type');
  if (contentType) headers.set('content-type', contentType);

  if (requireAdminKey) {
    const adminKey = request.headers.get('x-admin-key')?.trim();
    if (!adminKey) {
      return NextResponse.json(
        { error: 'X-Admin-Key is required' },
        { status: 401, headers: noStoreHeaders },
      );
    }
    headers.set('x-admin-key', adminKey);
  }

  const init: RequestInit = {
    method: request.method,
    headers,
    cache: 'no-store',
  };
  if (request.method !== 'GET' && request.method !== 'HEAD') {
    init.body = await request.text();
  }

  try {
    const upstream = await fetch(backendUrl(path), init);
    const responseHeaders = new Headers(noStoreHeaders);
    const upstreamContentType = upstream.headers.get('content-type');
    if (upstreamContentType) responseHeaders.set('content-type', upstreamContentType);
    return new Response(upstream.body, {
      status: upstream.status,
      headers: responseHeaders,
    });
  } catch (error) {
    console.error('Tunly backend request failed', error);
    return NextResponse.json(
      { error: 'Tunly backend is unavailable' },
      { status: 502, headers: noStoreHeaders },
    );
  }
}
