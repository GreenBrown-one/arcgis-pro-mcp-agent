using System.Text.Json;
using ArcGISProAgent.Contracts;

namespace ArcGISProAgent.GeoVault;

/// <summary>
/// Trusted, code-reviewed extension point. Never load adapters from a model response,
/// user GIS data, reflection/plugin paths, or network configuration.
/// </summary>
public interface IPrivacyOperationAdapter
{
    int ContractVersion { get; }
    CapabilityDescriptor Capability { get; }
    IReadOnlySet<string> PublicOutputProperties { get; }
    object Rehydrate(JsonElement anonymousArguments, TokenVault localVault);
    object Sanitize(JsonElement localResult, TokenVault localVault);
    // Called locally before egress. Throw or return false when task utility is inadequate.
    bool ValidateUtility(JsonElement localResult, JsonElement safeResult);
}
