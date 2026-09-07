using System.Security.Cryptography;
using ArcGISProAgent.Contracts;

namespace ArcGISProAgent.GeoVault;

/// <summary>Serializes requests and revokes every handle when the trusted project identity changes.</summary>
public sealed class GeoVaultHost : IDisposable
{
    private readonly string directory;
    private readonly IPrivacyOperationAdapter[] _adapters;
    private readonly ILocalKeyProvider _keyProvider;
    public GeoVaultHost(string directory, IEnumerable<IPrivacyOperationAdapter>? adapters = null, ILocalKeyProvider? keyProvider = null)
    {
        this.directory = directory;
        _adapters = (adapters ?? []).ToArray();
        _keyProvider = keyProvider ?? new DpapiKeyProvider(directory);
    }
    private readonly SemaphoreSlim _gate = new(1, 1);
    private TokenVault? _vault;
    private PrivacyGateway? _gateway;
    private string? _project;
    private string? _snapshotPath;
    private bool _disposed;

    public async Task<BridgeResponse> DispatchAsync(BridgeRequest request,
        Func<CancellationToken, Task<string>> projectIdentity,
        Func<BridgeRequest, CancellationToken, Task<BridgeResponse>> local,
        CancellationToken ct)
    {
        await _gate.WaitAsync(ct).ConfigureAwait(false);
        try
        {
            ObjectDisposedException.ThrowIf(_disposed, this);
            var project = await projectIdentity(ct).ConfigureAwait(false);
            if (_gateway is null || project != _project)
            {
                Revoke();
                var (key, parameters) = _keyProvider.Load();
                try
                {
                    parameters.Validate();
                    var session = Convert.ToHexString(RandomNumberGenerator.GetBytes(24));
                    _vault = new TokenVault(new VaultCipher(key, project, parameters.Audience, session),
                        TimeSpan.FromMinutes(parameters.HandleLifetimeMinutes));
                    _snapshotPath = Path.Combine(directory, session + ".gvlt");
                    _gateway = new PrivacyGateway(_vault, _snapshotPath, _adapters);
                    _project = project;
                }
                finally { CryptographicOperations.ZeroMemory(key); }
            }
            var response = await _gateway.DispatchAsync(request, local, ct).ConfigureAwait(false);
            // Project switches during a request must not release a packet from a stale scope.
            if (!string.Equals(project, await projectIdentity(ct).ConfigureAwait(false), StringComparison.Ordinal))
            {
                Revoke();
                return PrivacyGateway.Blocked(request.RequestId);
            }
            return response;
        }
        catch (OperationCanceledException) when (ct.IsCancellationRequested) { throw; }
        catch { Revoke(); return PrivacyGateway.Blocked(request.RequestId.Length <= 128 ? request.RequestId : string.Empty); }
        finally { _gate.Release(); }
    }

    private void Revoke()
    {
        _vault?.Dispose();
        _vault = null;
        _gateway = null;
        _project = null;
        // Old snapshots cannot be used by a new session. Best-effort deletion of ciphertext only.
        try { if (_snapshotPath is not null && File.Exists(_snapshotPath)) File.Delete(_snapshotPath); } catch { }
        _snapshotPath = null;
    }

    public void Dispose()
    {
        _gate.Wait();
        try { _disposed = true; Revoke(); }
        finally { _gate.Release(); }
    }
}
