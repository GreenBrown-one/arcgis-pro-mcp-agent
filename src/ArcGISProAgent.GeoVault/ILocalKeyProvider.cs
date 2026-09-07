namespace ArcGISProAgent.GeoVault;

/// <summary>Trusted-process secret slot for DPAPI today, TPM/service-backed provisioning later.</summary>
public interface ILocalKeyProvider
{
    // Ownership of this byte array transfers to the caller, which must zero it after key derivation.
    (byte[] MasterKey, PrivacyParameters Parameters) Load();
}

public sealed class DpapiKeyProvider(string directory) : ILocalKeyProvider
{
    public (byte[] MasterKey, PrivacyParameters Parameters) Load() => ProtectedLocalStore.Load(directory);
}
