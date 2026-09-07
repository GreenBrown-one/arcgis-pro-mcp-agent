using System.Security.Cryptography;
using System.Text;
using System.Text.Json;

namespace ArcGISProAgent.GeoVault;

/// <summary>Versioned authenticated encryption. No production key is embedded in code.</summary>
public sealed class VaultCipher : IDisposable
{
    private readonly byte[] _key;
    private readonly byte[] _aad;
    private bool _disposed;
    public const int MaximumPlaintextBytes = 4 * 1024 * 1024;

    public VaultCipher(byte[] masterKey, string project, string audience, string session)
    {
        if (masterKey.Length != 32 || new[] { project, audience, session }.Any(string.IsNullOrWhiteSpace))
            throw new ArgumentException("Invalid vault scope or key.");
        // JSON array avoids ambiguous concatenation and binds the entire scope to the tag.
        _aad = JsonSerializer.SerializeToUtf8Bytes(new[] { "GeoVault/v1", project, audience, session });
        _key = HKDF.DeriveKey(HashAlgorithmName.SHA256, masterKey, 32,
            SHA256.HashData(_aad), Encoding.UTF8.GetBytes("GeoVault/AES-256-GCM/token-vault"));
    }

    public byte[] Encrypt(ReadOnlySpan<byte> plaintext)
    {
        ObjectDisposedException.ThrowIf(_disposed, this);
        if (plaintext.Length > MaximumPlaintextBytes) throw new InvalidDataException("Vault limit exceeded.");
        // GV01 | 96-bit nonce | 128-bit tag | ciphertext
        var envelope = new byte[32 + plaintext.Length];
        "GV01"u8.CopyTo(envelope);
        RandomNumberGenerator.Fill(envelope.AsSpan(4, 12));
        using var aes = new AesGcm(_key, 16);
        aes.Encrypt(envelope.AsSpan(4, 12), plaintext, envelope.AsSpan(32), envelope.AsSpan(16, 16), _aad);
        return envelope;
    }

    public byte[] Decrypt(ReadOnlySpan<byte> envelope)
    {
        ObjectDisposedException.ThrowIf(_disposed, this);
        if (envelope.Length < 32 || envelope.Length > MaximumPlaintextBytes + 32 || !envelope[..4].SequenceEqual("GV01"u8))
            throw new CryptographicException("Vault authentication failed.");
        var plaintext = new byte[envelope.Length - 32];
        try
        {
            using var aes = new AesGcm(_key, 16);
            aes.Decrypt(envelope.Slice(4, 12), envelope[32..], envelope.Slice(16, 16), plaintext, _aad);
            return plaintext;
        }
        catch
        {
            CryptographicOperations.ZeroMemory(plaintext);
            throw;
        }
    }

    public void Dispose()
    {
        CryptographicOperations.ZeroMemory(_key);
        _disposed = true;
    }
}
