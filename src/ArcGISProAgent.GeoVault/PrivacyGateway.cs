using System.Text.Json;
using System.Text.Json.Serialization;
using ArcGISProAgent.Contracts;

namespace ArcGISProAgent.GeoVault;

/// <summary>Single trusted egress boundary. Unknown operations fail before local dispatch.</summary>
public sealed class PrivacyGateway
{
    private readonly TokenVault vault;
    private readonly string vaultPath;
    private readonly IReadOnlyDictionary<string, IPrivacyOperationAdapter> _adapters;
    private readonly Dictionary<string, HashSet<string>> _adapterProperties = new(StringComparer.Ordinal);
    private readonly List<CapabilityDescriptor> _extensionCapabilities = [];

    public PrivacyGateway(TokenVault vault, string vaultPath, IEnumerable<IPrivacyOperationAdapter>? adapters = null)
    {
        this.vault = vault;
        this.vaultPath = vaultPath;
        var registry = new Dictionary<string, IPrivacyOperationAdapter>(StringComparer.Ordinal);
        foreach (var adapter in adapters ?? [])
        {
            var capability = adapter.Capability;
            if (adapter.ContractVersion != 1 || string.IsNullOrEmpty(capability.Id) || capability.Id.Length > 64
                || capability.Id.Any(c => !(c is >= 'a' and <= 'z' or >= '0' and <= '9' or '.' or '_'))
                || !Enum.IsDefined(capability.Risk) || AllowedOperations.Contains(capability.Id)
                || !registry.TryAdd(capability.Id, adapter))
                throw new InvalidDataException("Privacy adapter registration rejected.");
            var properties = new HashSet<string>(adapter.PublicOutputProperties, StringComparer.Ordinal);
            if (properties.Count > 100 || properties.Any(p => p.Length is < 1 or > 64 || p.Any(c => !char.IsAsciiLetterOrDigit(c) && c != '_')))
                throw new InvalidDataException("Privacy adapter schema rejected.");
            _adapterProperties.Add(capability.Id, properties);
            // Do not echo extension-supplied display names, versions, or other metadata.
            _extensionCapabilities.Add(capability with { Version = BridgeProtocol.Current,
                DisplayName = "private", Module = "private", MinimumArcGisProVersion = "3.7" });
        }
        _adapters = registry;
    }
    private static readonly HashSet<string> AllowedOperations = new(StringComparer.Ordinal)
    {
        "connection.health", "context.describe", "layers.list", "layers.describe", "layers.fields",
        "map_view.activate", "map_view.zoom_to_layer"
    };
    private static readonly JsonSerializerOptions StrictJson = new(BridgeJson.Options)
    {
        PropertyNameCaseInsensitive = false,
        UnmappedMemberHandling = JsonUnmappedMemberHandling.Disallow
    };
    private static readonly HashSet<string> PublicLiterals = new(StringComparer.Ordinal)
    {
        "private", "unknown", "available", "unavailable", "not_applicable",
        "FeatureLayer", "GroupLayer", "RasterLayer", "Layer", "Map", "Scene", "Layout",
        "Point", "Multipoint", "Polyline", "Polygon", "Multipatch",
        "SmallInteger", "Integer", "BigInteger", "Single", "Double", "String", "Date", "DateOnly", "TimeOnly",
        "TimestampOffset", "OID", "Geometry", "Blob", "Raster", "GUID", "GlobalID", "XML"
    };
    private static readonly HashSet<string> PublicProperties = new(StringComparer.Ordinal)
    {
        "project", "activeView", "name", "path", "hasUnsavedChanges", "items", "uri", "kind", "isActive", "extent",
        "layers", "longName", "layerType", "parentUri", "depth", "visible", "isFeatureLayer", "sourceType", "sourcePath",
        "geometryType", "spatialReference", "connectionStatus", "featureCount", "layerUri", "fields", "alias", "fieldType",
        "isNullable", "isEditable", "domainName", "itemUri", "activated", "completed"
    };

    public static IReadOnlyList<CapabilityDescriptor> Capabilities => OperationCatalog.All
        .Where(x => AllowedOperations.Contains(x.Id)).ToArray();

    public async Task<BridgeResponse> DispatchAsync(BridgeRequest request,
        Func<BridgeRequest, CancellationToken, Task<BridgeResponse>> local, CancellationToken ct)
    {
        try
        {
            ct.ThrowIfCancellationRequested();
            if (request.RequestId.Length > 128) return Blocked(string.Empty);
            _adapters.TryGetValue(request.Operation, out var adapter);
            if (!AllowedOperations.Contains(request.Operation) && adapter is null) return Blocked(request.RequestId);
            // RequestId remains a caller-supplied correlation ID, never replaced with local data.
            ValidateObject(request.Arguments);
            var localArguments = adapter is null ? Rehydrate(request) : adapter.Rehydrate(request.Arguments, vault);
            var response = await local(request with
            {
                Arguments = JsonSerializer.SerializeToElement(localArguments, BridgeJson.Options)
            }, ct).ConfigureAwait(false);
            if (!response.Ok || response.Data is null) return Blocked(request.RequestId);
            var sanitized = adapter is null ? Sanitize(request.Operation, response.Data.Value) : adapter.Sanitize(response.Data.Value, vault);
            var packet = BridgeResponse.Success(request.RequestId, sanitized);
            if (adapter is not null && !adapter.ValidateUtility(response.Data.Value, packet.Data!.Value))
                return Blocked(request.RequestId);
            // Health includes static, code-owned capability/version strings, never local ones.
            if (request.Operation != "connection.health") Inspect(packet.Data!.Value,
                adapter is null ? PublicProperties : _adapterProperties[request.Operation]);
            if (JsonSerializer.SerializeToUtf8Bytes(packet, BridgeJson.Options).Length > 256 * 1024)
                return Blocked(request.RequestId);
            // A failed vault write must not release handles with uncommitted mappings.
            vault.Save(vaultPath);
            return packet;
        }
        catch (OperationCanceledException) when (ct.IsCancellationRequested) { throw; }
        catch { return Blocked(request.RequestId.Length <= 128 ? request.RequestId : string.Empty); }
    }

    public static BridgeResponse Blocked(string requestId) => BridgeResponse.Failure(
        requestId, "privacy_blocked", "GeoVault blocked this operation. Use local ArcGIS or configure GeoVault locally.");

    private object Rehydrate(BridgeRequest request)
    {
        return request.Operation switch
        {
            "connection.health" or "context.describe" => Read<ContextDescribeArguments>(request),
            "layers.list" => Read<ListLayersArguments>(request),
            "layers.describe" => new DescribeLayerArguments(Layer(Read<DescribeLayerArguments>(request).LayerUri)),
            "layers.fields" => new ListFieldsArguments(Layer(Read<ListFieldsArguments>(request).LayerUri)),
            "map_view.activate" => new ActivateViewArguments(vault.Resolve(Read<ActivateViewArguments>(request).ItemUri, HandleKind.View)),
            "map_view.zoom_to_layer" => RehydrateZoom(Read<ZoomToLayerArguments>(request)),
            _ => throw new InvalidDataException()
        };
    }

    private string Layer(string token) => vault.Resolve(token, HandleKind.Layer);
    private ZoomToLayerArguments RehydrateZoom(ZoomToLayerArguments args) => args with { LayerUri = Layer(args.LayerUri) };

    private static T Read<T>(BridgeRequest request)
    {
        ValidateObject(request.Arguments);
        return request.Arguments.Deserialize<T>(StrictJson) ?? throw new InvalidDataException();
    }

    private static void ValidateObject(JsonElement arguments)
    {
        if (arguments.ValueKind != JsonValueKind.Object) throw new InvalidDataException();
        var names = arguments.EnumerateObject().Select(x => x.Name).ToArray();
        if (names.Distinct(StringComparer.Ordinal).Count() != names.Length) throw new InvalidDataException();
    }

    private object Sanitize(string operation, JsonElement data) => operation switch
    {
        "connection.health" => Health(),
        "context.describe" => Context(ReadData<ContextDescription>(data)),
        "layers.list" => new LayerListResult(ReadData<LayerListResult>(data).Layers.Select(LayerSummary).ToArray()),
        "layers.describe" => LayerDescription(ReadData<LayerDescription>(data)),
        "layers.fields" => Fields(ReadData<LayerFieldsResult>(data)),
        "map_view.activate" => Activate(ReadData<ActivateViewResult>(data)),
        "map_view.zoom_to_layer" => new ZoomResult(ReadData<ZoomResult>(data).Completed),
        _ => throw new InvalidDataException()
    };

    private static T ReadData<T>(JsonElement data) => data.Deserialize<T>(BridgeJson.Options) ?? throw new InvalidDataException();
    private BridgeHealth Health() => new(true, BridgeProtocol.Current,
        "0.2.0-preview.1+geovault", "private", null, null, Capabilities.Concat(_extensionCapabilities).ToArray());
    private string Handle(HandleKind kind, string raw, string parent = "") => vault.Issue(kind, raw, parent);
    private static string Literal(string? value) => value is not null && PublicLiterals.Contains(value) ? value : "unknown";
    private static ProjectItemKind Kind(ProjectItemKind kind) => Enum.IsDefined(kind) ? kind : throw new InvalidDataException();

    private ContextDescription Context(ContextDescription context)
    {
        var project = context.Project;
        var active = context.ActiveView;
        return new ContextDescription(project is null ? null : new ProjectSummary(
            Handle(HandleKind.Project, project.Path ?? project.Name), null, project.HasUnsavedChanges,
            project.Items.Select(item => new ProjectItemSummary(
                Handle(HandleKind.View, item.Uri), Handle(HandleKind.View, item.Uri), Kind(item.Kind), item.IsActive)).ToArray()),
            active is null ? null : new ActiveViewSummary(Handle(HandleKind.View, active.Uri),
                Handle(HandleKind.View, active.Uri), Kind(active.Kind), null));
    }

    private LayerSummary LayerSummary(LayerSummary layer)
    {
        if (layer.Depth is < 0 or > 100) throw new InvalidDataException();
        var token = Handle(HandleKind.Layer, layer.Uri);
        return new LayerSummary(token, token, token, Literal(layer.LayerType),
            layer.ParentUri is null ? null : Handle(HandleKind.Layer, layer.ParentUri), layer.Depth, layer.Visible, layer.IsFeatureLayer);
    }

    private LayerDescription LayerDescription(LayerDescription layer)
    {
        var token = Handle(HandleKind.Layer, layer.Uri);
        return new LayerDescription(token, token, Literal(layer.LayerType), null, null,
            layer.GeometryType is null ? null : Literal(layer.GeometryType), null, Literal(layer.ConnectionStatus), null);
    }

    private LayerFieldsResult Fields(LayerFieldsResult result) => new(Handle(HandleKind.Layer, result.LayerUri),
        result.Fields.Select(field => new FieldSummary(
            Handle(HandleKind.Field, field.Name, result.LayerUri), Handle(HandleKind.Field, field.Name, result.LayerUri),
            Literal(field.FieldType), field.IsNullable, field.IsEditable, null)).ToArray());

    private ActivateViewResult Activate(ActivateViewResult result) => new(Handle(HandleKind.View, result.ItemUri), result.Activated);

    private void Inspect(JsonElement element, IReadOnlySet<string> properties)
    {
        switch (element.ValueKind)
        {
            case JsonValueKind.Object:
                foreach (var property in element.EnumerateObject())
                {
                    if (!properties.Contains(property.Name)) throw new InvalidDataException("Egress schema rejected.");
                    Inspect(property.Value, properties);
                }
                break;
            case JsonValueKind.Array:
                foreach (var item in element.EnumerateArray()) Inspect(item, properties);
                break;
            case JsonValueKind.String:
                var value = element.GetString()!;
                if (!PublicLiterals.Contains(value) && !vault.IsIssued(value)) throw new InvalidDataException("Egress rejected.");
                break;
        }
    }
}
