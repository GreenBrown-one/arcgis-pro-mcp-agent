using System.Security.Cryptography;
using System.Text.Json;

namespace ArcGISProAgent.GeoVault;

public enum HandleKind { Project, View, Layer, Field, Entity }

/// <summary>Trusted-process API only; never register this class as MCP tools.</summary>
public sealed class TokenVault : IDisposable
{
    private sealed record Entry(HandleKind Kind, string Value, string Parent, DateTimeOffset Expires);
    private readonly Dictionary<string, Entry> _entries = new(StringComparer.Ordinal);
    private readonly VaultCipher _cipher;
    private readonly TimeProvider _clock;
    private readonly TimeSpan _lifetime;
    private bool _disposed;
    public const int MaximumEntries = 10000;

    public TokenVault(VaultCipher cipher, TimeSpan lifetime, TimeProvider? clock = null)
    {
        if (lifetime < TimeSpan.FromMinutes(1) || lifetime > TimeSpan.FromHours(8))
            throw new ArgumentOutOfRangeException(nameof(lifetime));
        _cipher = cipher;
        _lifetime = lifetime;
        _clock = clock ?? TimeProvider.System;
    }

    public string Issue(HandleKind kind, string value, string parent = "")
    {
        ObjectDisposedException.ThrowIf(_disposed, this);
        if (!Enum.IsDefined(kind) || string.IsNullOrEmpty(value) || value.Length > 8192 || parent.Length > 8192)
            throw new InvalidDataException("Invalid local object.");
        var now = _clock.GetUtcNow();
        foreach (var key in _entries.Where(x => x.Value.Expires <= now).Select(x => x.Key).ToArray()) _entries.Remove(key);
        foreach (var pair in _entries)
            if (pair.Value.Kind == kind && pair.Value.Value == value && pair.Value.Parent == parent) return pair.Key;
        if (_entries.Count >= MaximumEntries) throw new InvalidDataException("Vault capacity exceeded.");
        string token;
        do { token = "H_" + Convert.ToHexString(RandomNumberGenerator.GetBytes(24)); } while (_entries.ContainsKey(token));
        _entries.Add(token, new Entry(kind, value, parent, now + _lifetime));
        return token;
    }

    public string Resolve(string token, HandleKind kind, string parent = "")
    {
        ObjectDisposedException.ThrowIf(_disposed, this);
        if (!_entries.TryGetValue(token, out var entry) || entry.Kind != kind || entry.Parent != parent
            || entry.Expires <= _clock.GetUtcNow()) throw new InvalidDataException("Handle rejected.");
        return entry.Value;
    }

    public bool IsIssued(string value) => !_disposed && _entries.TryGetValue(value, out var entry)
        && entry.Expires > _clock.GetUtcNow();

    public void Save(string path)
    {
        ObjectDisposedException.ThrowIf(_disposed, this);
        var bytes = JsonSerializer.SerializeToUtf8Bytes(_entries);
        try { ProtectedLocalStore.AtomicWrite(path, _cipher.Encrypt(bytes)); }
        finally { CryptographicOperations.ZeroMemory(bytes); }
    }

    public void Restore(string path)
    {
        ObjectDisposedException.ThrowIf(_disposed, this);
        if (new FileInfo(path).Length > VaultCipher.MaximumPlaintextBytes + 32) throw new InvalidDataException("Vault limit exceeded.");
        var bytes = _cipher.Decrypt(File.ReadAllBytes(path));
        try
        {
            var entries = JsonSerializer.Deserialize<Dictionary<string, Entry>>(bytes) ?? throw new InvalidDataException();
            if (entries.Count > MaximumEntries || entries.Any(x => x.Key.Length != 50 || !x.Key.StartsWith("H_", StringComparison.Ordinal)
                || !Enum.IsDefined(x.Value.Kind) || string.IsNullOrEmpty(x.Value.Value) || x.Value.Value.Length > 8192))
                throw new InvalidDataException("Vault records rejected.");
            _entries.Clear();
            foreach (var pair in entries.Where(x => x.Value.Expires > _clock.GetUtcNow())) _entries.Add(pair.Key, pair.Value);
        }
        finally { CryptographicOperations.ZeroMemory(bytes); }
    }

    public void Dispose()
    {
        _entries.Clear(); // Managed strings cannot be reliably zeroed; OS isolation is still required.
        _cipher.Dispose();
        _disposed = true;
    }
}
