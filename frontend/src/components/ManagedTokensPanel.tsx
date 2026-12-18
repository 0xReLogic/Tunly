'use client';

import { useState, type FormEvent } from 'react';
import { Button } from './ui/button';

interface ManagedToken {
  id: string;
  created_at: number;
  created_by: string;
  last_used: number | null;
  expires_at: number | null;
  permissions: string[];
  status: 'active' | 'revoked' | 'expired';
}

interface CreatedToken {
  token: string;
  metadata: ManagedToken;
}

function isManagedToken(value: unknown): value is ManagedToken {
  if (!value || typeof value !== 'object') return false;
  const token = value as Record<string, unknown>;
  const validStatuses = ['active', 'revoked', 'expired'];
  return (
    typeof token.id === 'string' &&
    typeof token.created_at === 'number' &&
    typeof token.created_by === 'string' &&
    (typeof token.last_used === 'number' || token.last_used === null) &&
    (typeof token.expires_at === 'number' || token.expires_at === null) &&
    Array.isArray(token.permissions) &&
    token.permissions.every((permission) => typeof permission === 'string') &&
    typeof token.status === 'string' &&
    validStatuses.includes(token.status)
  );
}

function isCreatedToken(value: unknown): value is CreatedToken {
  if (!value || typeof value !== 'object') return false;
  const created = value as Record<string, unknown>;
  return typeof created.token === 'string' && isManagedToken(created.metadata);
}

function parseJson(text: string): unknown {
  if (!text) return null;
  try {
    return JSON.parse(text);
  } catch {
    return text;
  }
}

function errorMessage(value: unknown, fallback: string): string {
  if (typeof value === 'string' && value) return value;
  if (value && typeof value === 'object') {
    const body = value as Record<string, unknown>;
    if (typeof body.error === 'string') return body.error;
    if (typeof body.message === 'string') return body.message;
  }
  return fallback;
}

function formatDate(timestamp: number | null): string {
  return timestamp ? new Date(timestamp * 1_000).toLocaleString() : 'Never';
}

export function ManagedTokensPanel() {
  const [adminKey, setAdminKey] = useState('');
  const [tokens, setTokens] = useState<ManagedToken[]>([]);
  const [createdBy, setCreatedBy] = useState('dashboard');
  const [expiry, setExpiry] = useState('2592000');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [oneTimeToken, setOneTimeToken] = useState<string | null>(null);

  const sendAdminRequest = async (path: string, init: RequestInit = {}) => {
    const headers = new Headers(init.headers);
    headers.set('X-Admin-Key', adminKey);
    const response = await fetch(path, { ...init, cache: 'no-store', headers });
    const result = parseJson(await response.text());
    if (!response.ok) {
      throw new Error(errorMessage(result, `Request failed (${response.status})`));
    }
    return result;
  };

  const loadTokens = async (event?: FormEvent) => {
    event?.preventDefault();
    if (!adminKey.trim()) {
      setError('Enter the server admin key to manage tokens.');
      return;
    }
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      const result = await sendAdminRequest('/api/admin/tokens');
      if (!Array.isArray(result)) {
        throw new Error('The backend returned an invalid token list.');
      }
      const managedTokens = result.filter(isManagedToken);
      if (managedTokens.length !== result.length) {
        throw new Error('The backend returned an invalid token list.');
      }
      setTokens(managedTokens);
    } catch (requestError) {
      setError(requestError instanceof Error ? requestError.message : 'Unable to load tokens.');
    } finally {
      setBusy(false);
    }
  };

  const createToken = async (event: FormEvent) => {
    event.preventDefault();
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      const result = await sendAdminRequest('/api/admin/tokens', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          created_by: createdBy,
          expires_in_secs: expiry === 'never' ? null : Number(expiry),
          permissions: ['tunnel:connect', 'tunnel:proxy'],
        }),
      });
      if (!isCreatedToken(result)) throw new Error('The backend returned an invalid token.');
      setOneTimeToken(result.token);
      setNotice('Token created. Copy the secret now; it will not be shown again.');
      await loadTokens();
    } catch (requestError) {
      setError(requestError instanceof Error ? requestError.message : 'Unable to create token.');
    } finally {
      setBusy(false);
    }
  };

  const revokeToken = async (token: ManagedToken) => {
    if (!window.confirm(`Revoke token ${token.id}?`)) return;
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      await sendAdminRequest('/api/admin/tokens/revoke', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ id: token.id }),
      });
      setNotice(`Token ${token.id} revoked.`);
      await loadTokens();
    } catch (requestError) {
      setError(requestError instanceof Error ? requestError.message : 'Unable to revoke token.');
    } finally {
      setBusy(false);
    }
  };

  const rotateToken = async (token: ManagedToken) => {
    if (!window.confirm(`Rotate ${token.id}? The current token will be revoked.`)) return;
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      const result = await sendAdminRequest('/api/admin/tokens/rotate', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ id: token.id }),
      });
      if (!isCreatedToken(result)) throw new Error('The backend returned an invalid token.');
      setOneTimeToken(result.token);
      setNotice('Token rotated. Copy the new secret now; it will not be shown again.');
      await loadTokens();
    } catch (requestError) {
      setError(requestError instanceof Error ? requestError.message : 'Unable to rotate token.');
    } finally {
      setBusy(false);
    }
  };

  const copyToken = async () => {
    if (!oneTimeToken) return;
    try {
      await navigator.clipboard.writeText(oneTimeToken);
      setNotice('Token copied to clipboard.');
    } catch {
      setError('Clipboard access was denied. Select and copy the token manually.');
    }
  };

  return (
    <section className="space-y-6" aria-label="Managed tokens">
      <div className="rounded-lg border border-slate-200 bg-white p-6 dark:border-slate-800 dark:bg-slate-900">
        <h3 className="text-lg font-bold text-slate-900 dark:text-white">Admin access</h3>
        <p className="mt-1 text-sm text-slate-600 dark:text-slate-400">
          Enter the server&apos;s <code>TUNLY_ADMIN_KEY</code>. It stays in this page&apos;s memory and
          is cleared when you leave or refresh.
        </p>
        <form className="mt-4 flex flex-col gap-3 sm:flex-row" onSubmit={loadTokens}>
          <input
            type="password"
            autoComplete="current-password"
            aria-label="Server admin key"
            value={adminKey}
            onChange={(event) => {
              setAdminKey(event.target.value);
              setTokens([]);
            }}
            placeholder="Server admin key"
            className="min-w-0 flex-1 rounded-md border border-slate-300 bg-white px-3 py-2 text-sm text-slate-900 dark:border-slate-700 dark:bg-slate-950 dark:text-white"
          />
          <Button type="submit" disabled={busy || !adminKey.trim()}>
            {busy ? 'Working…' : 'Load tokens'}
          </Button>
        </form>
      </div>

      {error && (
        <p role="alert" className="rounded-md border border-red-200 bg-red-50 p-3 text-sm text-red-700 dark:border-red-900 dark:bg-red-950/30 dark:text-red-300">
          {error}
        </p>
      )}
      {notice && (
        <p role="status" className="rounded-md border border-emerald-200 bg-emerald-50 p-3 text-sm text-emerald-700 dark:border-emerald-900 dark:bg-emerald-950/30 dark:text-emerald-300">
          {notice}
        </p>
      )}

      {oneTimeToken && (
        <div className="rounded-lg border border-amber-300 bg-amber-50 p-5 dark:border-amber-800 dark:bg-amber-950/30">
          <div className="flex flex-col gap-3 sm:flex-row sm:items-start sm:justify-between">
            <div className="min-w-0">
              <h3 className="font-bold text-amber-950 dark:text-amber-200">One-time token secret</h3>
              <p className="mt-1 text-xs text-amber-900 dark:text-amber-300">
                Save it now. The server stores only its hash.
              </p>
            </div>
            <Button type="button" variant="outline" size="sm" onClick={copyToken}>
              Copy token
            </Button>
          </div>
          <textarea
            aria-label="New token secret"
            readOnly
            value={oneTimeToken}
            rows={3}
            className="mt-4 w-full resize-y rounded-md border border-amber-300 bg-white p-3 font-mono text-xs text-slate-900 dark:border-amber-800 dark:bg-slate-950 dark:text-white"
          />
          <button
            type="button"
            onClick={() => setOneTimeToken(null)}
            className="mt-2 text-xs font-medium text-amber-900 underline dark:text-amber-300"
          >
            Hide secret
          </button>
        </div>
      )}

      {adminKey.trim() && (
        <>
          <form
            onSubmit={createToken}
            className="grid gap-4 rounded-lg border border-slate-200 bg-white p-6 dark:border-slate-800 dark:bg-slate-900 md:grid-cols-4 md:items-end"
          >
            <label className="block text-sm font-medium text-slate-700 dark:text-slate-300">
              Created by
              <input
                required
                maxLength={128}
                value={createdBy}
                onChange={(event) => setCreatedBy(event.target.value)}
                className="mt-1 block w-full rounded-md border border-slate-300 bg-white px-3 py-2 text-slate-900 dark:border-slate-700 dark:bg-slate-950 dark:text-white"
              />
            </label>
            <label className="block text-sm font-medium text-slate-700 dark:text-slate-300">
              Expiration
              <select
                value={expiry}
                onChange={(event) => setExpiry(event.target.value)}
                className="mt-1 block w-full rounded-md border border-slate-300 bg-white px-3 py-2 text-slate-900 dark:border-slate-700 dark:bg-slate-950 dark:text-white"
              >
                <option value="3600">1 hour</option>
                <option value="86400">1 day</option>
                <option value="2592000">30 days</option>
                <option value="7776000">90 days</option>
                <option value="never">Never</option>
              </select>
            </label>
            <div className="text-sm text-slate-600 dark:text-slate-400 md:col-span-1">
              Permissions: <span className="font-mono">tunnel:connect</span> and{' '}
              <span className="font-mono">tunnel:proxy</span>
            </div>
            <Button type="submit" disabled={busy || !createdBy.trim()}>
              Create token
            </Button>
          </form>

          <div className="overflow-x-auto rounded-lg border border-slate-200 bg-white dark:border-slate-800 dark:bg-slate-900">
            <div className="flex items-center justify-between border-b border-slate-200 p-5 dark:border-slate-800">
              <div>
                <h3 className="font-bold text-slate-900 dark:text-white">Managed tokens</h3>
                <p className="mt-1 text-xs text-slate-500 dark:text-slate-400">
                  Secrets are shown only once at creation or rotation.
                </p>
              </div>
              <Button type="button" variant="outline" size="sm" onClick={() => void loadTokens()} disabled={busy}>
                Refresh
              </Button>
            </div>
            <table className="w-full min-w-[850px] text-left text-sm">
              <thead className="bg-slate-50 text-xs uppercase text-slate-500 dark:bg-slate-950 dark:text-slate-400">
                <tr>
                  <th className="px-4 py-3">Token</th>
                  <th className="px-4 py-3">Created by</th>
                  <th className="px-4 py-3">Created</th>
                  <th className="px-4 py-3">Last used</th>
                  <th className="px-4 py-3">Expires</th>
                  <th className="px-4 py-3">Permissions</th>
                  <th className="px-4 py-3">Status</th>
                  <th className="px-4 py-3">Actions</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-200 dark:divide-slate-800">
                {tokens.map((token) => (
                  <tr key={token.id}>
                    <td className="px-4 py-3 font-mono text-xs text-slate-800 dark:text-slate-200">
                      {token.id}
                    </td>
                    <td className="px-4 py-3 text-slate-700 dark:text-slate-300">{token.created_by}</td>
                    <td className="px-4 py-3 text-slate-700 dark:text-slate-300">
                      {formatDate(token.created_at)}
                    </td>
                    <td className="px-4 py-3 text-slate-700 dark:text-slate-300">
                      {formatDate(token.last_used)}
                    </td>
                    <td className="px-4 py-3 text-slate-700 dark:text-slate-300">
                      {formatDate(token.expires_at)}
                    </td>
                    <td className="px-4 py-3 text-xs text-slate-700 dark:text-slate-300">
                      {token.permissions.join(', ')}
                    </td>
                    <td className="px-4 py-3">
                      <span
                        className={`rounded-full px-2 py-1 text-xs font-semibold ${
                          token.status === 'active'
                            ? 'bg-emerald-100 text-emerald-800 dark:bg-emerald-900/40 dark:text-emerald-300'
                            : 'bg-slate-100 text-slate-700 dark:bg-slate-800 dark:text-slate-300'
                        }`}
                      >
                        {token.status}
                      </span>
                    </td>
                    <td className="px-4 py-3">
                      {token.status === 'active' && (
                        <div className="flex gap-2">
                          <Button
                            type="button"
                            variant="outline"
                            size="sm"
                            disabled={busy}
                            onClick={() => void rotateToken(token)}
                          >
                            Rotate
                          </Button>
                          <Button
                            type="button"
                            variant="destructive"
                            size="sm"
                            disabled={busy}
                            onClick={() => void revokeToken(token)}
                          >
                            Revoke
                          </Button>
                        </div>
                      )}
                    </td>
                  </tr>
                ))}
                {tokens.length === 0 && (
                  <tr>
                    <td colSpan={8} className="px-4 py-8 text-center text-slate-500 dark:text-slate-400">
                      Load tokens with a valid admin key to see them here.
                    </td>
                  </tr>
                )}
              </tbody>
            </table>
          </div>
        </>
      )}
    </section>
  );
}
