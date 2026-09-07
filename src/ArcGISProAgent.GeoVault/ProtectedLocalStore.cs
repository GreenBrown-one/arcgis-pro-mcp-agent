using System.Security.Cryptography;
using System.Text.Json;

namespace ArcGISProAgent.GeoVault;

public sealed record PrivacyParameters(string Audience = "codex", int HandleLifetimeMinutes = 30)
{
    public void Validate()
    {
        if (Audience is not ("codex" or "openai" or "claude" or "deepseek") || HandleLifetimeMinutes is < 1 or > 480)
            throw new InvalidDataException("Privacy parameters rejected.");
    }
}

/// <summary>Late secret binding under the trusted Windows identity. DPAPI is NOT same-user agent isolation.</summary>
public static class ProtectedLocalStore
{
    public static string DefaultDirectory => Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "ArcGISProAgent", "GeoVault");
    private static readonly byte[] Entropy = "ArcGISProAgent/GeoVault/config/v1"u8.ToArray();
    private sealed record Configuration(byte[] MasterKey, PrivacyParameters Parameters);

    public static void Initialize(string directory, PrivacyParameters parameters)
    {
        if (!OperatingSystem.IsWindows()) throw new PlatformNotSupportedException("GeoVault provisioning requires Windows DPAPI.");
        parameters.Validate();
        Directory.CreateDirectory(directory);
        var master = RandomNumberGenerator.GetBytes(32);
        var plaintext = JsonSerializer.SerializeToUtf8Bytes(new Configuration(master, parameters));
        try
        {
            var protectedBytes = ProtectedData.Protect(plaintext, Entropy, DataProtectionScope.CurrentUser);
            // CreateNew deliberately refuses to overwrite an existing key or a corrupt installation.
            using var file = new FileStream(Path.Combine(directory, "settings.dpapi"), FileMode.CreateNew, FileAccess.Write, FileShare.None);
            file.Write(protectedBytes);
            file.Flush(true);
        }
        finally
        {
            CryptographicOperations.ZeroMemory(master);
            CryptographicOperations.ZeroMemory(plaintext);
        }
    }

    public static (byte[] MasterKey, PrivacyParameters Parameters) Load(string directory)
    {
        if (!OperatingSystem.IsWindows()) throw new PlatformNotSupportedException("GeoVault requires Windows DPAPI.");
        var path = Path.Combine(directory, "settings.dpapi");
        if (new FileInfo(path).Length > 65536) throw new InvalidDataException("Configuration rejected.");
        var plaintext = ProtectedData.Unprotect(File.ReadAllBytes(path), Entropy, DataProtectionScope.CurrentUser);
        Configuration? config = null;
        try
        {
            config = JsonSerializer.Deserialize<Configuration>(plaintext) ?? throw new InvalidDataException();
            if (config.MasterKey.Length != 32) throw new InvalidDataException();
            config.Parameters.Validate();
            return (config.MasterKey, config.Parameters);
        }
        catch
        {
            if (config?.MasterKey is not null) CryptographicOperations.ZeroMemory(config.MasterKey);
            throw;
        }
        finally { CryptographicOperations.ZeroMemory(plaintext); }
    }

    internal static void AtomicWrite(string path, byte[] ciphertext)
    {
        var temporary = path + "." + Guid.NewGuid().ToString("N") + ".tmp";
        try
        {
            var options = new FileStreamOptions { Mode = FileMode.CreateNew, Access = FileAccess.Write, Share = FileShare.None };
            if (!OperatingSystem.IsWindows()) options.UnixCreateMode = UnixFileMode.UserRead | UnixFileMode.UserWrite;
            using (var file = new FileStream(temporary, options)) { file.Write(ciphertext); file.Flush(true); }
            File.Move(temporary, path, overwrite: true);
        }
        finally { if (File.Exists(temporary)) File.Delete(temporary); }
    }
}
