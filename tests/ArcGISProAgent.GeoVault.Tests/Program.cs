using System.Security.Cryptography;
using System.Text;
using System.Text.Json;
using ArcGISProAgent.Contracts;
using ArcGISProAgent.GeoVault;

var tests = new List<(string Name, Action Run)>
{
    ("AES roundtrip", () => { using var c = Cipher(); var p = "synthetic-secret"u8.ToArray(); Check(c.Decrypt(c.Encrypt(p)).SequenceEqual(p)); }),
    ("fresh nonce", () => { using var c = Cipher(); Check(!c.Encrypt("x"u8).SequenceEqual(c.Encrypt("x"u8))); }),
    ("tamper every envelope region", () => { using var c = Cipher(); var b = c.Encrypt("private"u8); foreach (var i in new[] { 0, 4, 16, 32 }) { var t = b.ToArray(); t[i] ^= 1; Throws(() => c.Decrypt(t)); } }),
    ("reject wrong master", () => { using var c = Cipher(); using var other = new VaultCipher(RandomNumberGenerator.GetBytes(32), "project", "codex", "session"); Throws(() => other.Decrypt(c.Encrypt("x"u8))); }),
    ("project audience session key isolation", () => { using var c = Cipher(); var b = c.Encrypt("x"u8); foreach (var s in new[] { ("other", "codex", "session"), ("project", "claude", "session"), ("project", "codex", "other") }) { using var other = new VaultCipher(TestKey(), s.Item1, s.Item2, s.Item3); Throws(() => other.Decrypt(b)); } }),
    ("truncated unknown version and oversized envelope", () => { using var c = Cipher(); Throws(() => c.Decrypt(new byte[2])); Throws(() => c.Decrypt(new byte[VaultCipher.MaximumPlaintextBytes + 33])); Throws(() => c.Encrypt(new byte[VaultCipher.MaximumPlaintextBytes + 1])); }),
    ("invalid master length", () => Throws(() => new VaultCipher(new byte[16], "p", "a", "s"))),
    ("disposed cipher rejects", () => { var c = Cipher(); c.Dispose(); Throws(() => c.Encrypt("x"u8)); }),
    ("token roundtrip stable within scope", () => { using var f = new Fixture(); var h = f.Vault.Issue(HandleKind.Layer, "private-layer"); Check(h.Length == 50); Check(f.Vault.Issue(HandleKind.Layer, "private-layer") == h); Check(f.Vault.Resolve(h, HandleKind.Layer) == "private-layer"); }),
    ("token type and parent isolation", () => { using var f = new Fixture(); var h = f.Vault.Issue(HandleKind.Field, "secret-field", "layer1"); Throws(() => f.Vault.Resolve(h, HandleKind.Layer)); Throws(() => f.Vault.Resolve(h, HandleKind.Field, "layer2")); }),
    ("forged token rejected", () => { using var f = new Fixture(); Throws(() => f.Vault.Resolve("H_" + new string('A', 48), HandleKind.Layer)); }),
    ("expiry enforced without reissue", () => { var clock = new FakeClock(); using var v = new TokenVault(Cipher(), TimeSpan.FromMinutes(1), clock); var h = v.Issue(HandleKind.Layer, "layer"); clock.Advance(TimeSpan.FromMinutes(2)); Throws(() => v.Resolve(h, HandleKind.Layer)); Check(!v.IsIssued(h)); Check(v.Issue(HandleKind.Layer, "layer") != h); }),
    ("expired session rejects handles", () => { using var a = new Fixture(); using var b = new Fixture(); var h = a.Vault.Issue(HandleKind.Layer, "layer"); Throws(() => b.Vault.Resolve(h, HandleKind.Layer)); }),
    ("vault encrypted durable roundtrip", () => { using var f = new Fixture(); var h = f.Vault.Issue(HandleKind.Entity, "SYNTHETIC-PRIVATE-NAME"); f.Vault.Save(f.Path); Check(!Encoding.UTF8.GetString(File.ReadAllBytes(f.Path)).Contains("SYNTHETIC-PRIVATE-NAME")); using var restored = new TokenVault(Cipher(), TimeSpan.FromMinutes(30)); restored.Restore(f.Path); Check(restored.Resolve(h, HandleKind.Entity) == "SYNTHETIC-PRIVATE-NAME"); }),
    ("vault tamper rejects restore", () => { using var f = new Fixture(); f.Vault.Save(f.Path); var b = File.ReadAllBytes(f.Path); b[^1] ^= 1; File.WriteAllBytes(f.Path, b); Throws(() => f.Vault.Restore(f.Path)); }),
    ("vault capacity fails closed", () => { using var f = new Fixture(); for (var i = 0; i < TokenVault.MaximumEntries; i++) f.Vault.Issue(HandleKind.Entity, i.ToString()); Throws(() => f.Vault.Issue(HandleKind.Entity, "one-too-many")); }),
    ("context strips path names and coordinates", () => { using var f = new Fixture(); var raw = new ContextDescription(new ProjectSummary("SENSITIVE", "C:/SENSITIVE/project.aprx", false, [new("SENSITIVE-view", "SENSITIVE", ProjectItemKind.Map, true)]), new("SENSITIVE-view", "SENSITIVE", ProjectItemKind.Map, new(123.456, 20, 124, 21, 4326))); var r = f.Call("context.describe", new { }, raw); Check(r.Ok); var json = r.Data!.Value.GetRawText(); Check(!json.Contains("SENSITIVE") && !json.Contains("123.456") && !json.Contains("4326")); Check(!json.Contains("extent") && !json.Contains("path")); }),
    ("layer handle local zoom roundtrip", () => { using var f = new Fixture(); var r = f.Call("layers.list", new { }, Layers()); var h = r.Data!.Value.GetProperty("layers")[0].GetProperty("uri").GetString()!; var zoom = f.Call("map_view.zoom_to_layer", new { layerUri = h, selectedOnly = false }, new ZoomResult(true)); Check(zoom.Ok); Check(f.LastRequest!.Arguments.GetProperty("layerUri").GetString() == "SENSITIVE-layer"); }),
    ("raw URI blocked before dispatch", () => { using var f = new Fixture(); Check(!f.Call("layers.describe", new { layerUri = "SENSITIVE-layer" }, new { }).Ok); Check(f.Calls == 0); }),
    ("wrong handle kind blocked before dispatch", () => { using var f = new Fixture(); var h = f.Vault.Issue(HandleKind.View, "private-view"); Check(!f.Call("layers.describe", new { layerUri = h }, new { }).Ok); Check(f.Calls == 0); }),
    ("unknown and sensitive operations denied", () => { using var f = new Fixture(); foreach (var op in new[] { "query.features", "query.spatial", "query.feature_count", "selection.describe", "selection.by_location", "map_view.zoom_to_extent", "future.export", "dump_vault", "get_master_key" }) Check(!f.Call(op, new { }, new { }).Ok); Check(f.Calls == 0); }),
    ("unknown request keys blocked", () => { using var f = new Fixture(); Check(!f.Call("layers.list", new { includeNested = true, bypassPrivacy = true }, Layers()).Ok); Check(f.Calls == 0); }),
    ("duplicate and wrong-case request keys blocked", () => { using var f = new Fixture(); foreach (var json in new[] { "{\"includeNested\":true,\"includeNested\":false}", "{\"IncludeNested\":true}" }) { var request = BridgeRequest.Create("layers.list", "test") with { Arguments = JsonDocument.Parse(json).RootElement.Clone() }; var r = f.Gateway.DispatchAsync(request, (q, ct) => { f.Calls++; return Task.FromResult(BridgeResponse.Success(q.RequestId, Layers())); }, default).GetAwaiter().GetResult(); Check(!r.Ok); } Check(f.Calls == 0); }),
    ("field names aliases domain and free-text type hidden", () => { using var f = new Fixture(); var h = f.Vault.Issue(HandleKind.Layer, "SENSITIVE-layer"); var result = f.Call("layers.fields", new { layerUri = h }, new LayerFieldsResult("SENSITIVE-layer", [new("SENSITIVE-field", "SENSITIVE-alias", "SENSITIVE-type", false, true, "SENSITIVE-domain")])); Check(result.Ok); Check(!result.Data!.Value.GetRawText().Contains("SENSITIVE")); }),
    ("describe suppresses count geometry CRS and source", () => { using var f = new Fixture(); var h = f.Vault.Issue(HandleKind.Layer, "SENSITIVE-layer"); var r = f.Call("layers.describe", new { layerUri = h }, new LayerDescription("SENSITIVE-layer", "SENSITIVE", "FeatureLayer", "SENSITIVE-source", "SENSITIVE-path", "Polygon", new(4326, "SENSITIVE-crs"), "available", 1777)); Check(r.Ok); var s = r.Data!.Value.GetRawText(); Check(!s.Contains("SENSITIVE") && !s.Contains("1777") && !s.Contains("4326")); }),
    ("local errors never echo details", () => { using var f = new Fixture(); var r = f.Gateway.DispatchAsync(BridgeRequest.Create("layers.list", "test"), (q, ct) => Task.FromResult(BridgeResponse.Failure(q.RequestId, "SENSITIVE-error", "C:/SENSITIVE", "SENSITIVE-password")), default).GetAwaiter().GetResult(); Check(!r.Ok && !JsonSerializer.Serialize(r).Contains("SENSITIVE")); }),
    ("local exceptions never echo details", () => { using var f = new Fixture(); var r = f.Gateway.DispatchAsync(BridgeRequest.Create("layers.list", "test"), (q, ct) => throw new Exception("SENSITIVE"), default).GetAwaiter().GetResult(); Check(!r.Ok && !JsonSerializer.Serialize(r).Contains("SENSITIVE")); }),
    ("vault write failure blocks egress", () => { using var f = new Fixture(); var gateway = new PrivacyGateway(f.Vault, System.IO.Path.Combine(f.Directory, "absent", "v.gvlt")); var r = gateway.DispatchAsync(BridgeRequest.Create("layers.list", "test"), (q, ct) => Task.FromResult(BridgeResponse.Success(q.RequestId, Layers())), default).GetAwaiter().GetResult(); Check(!r.Ok); }),
    ("health exposes only reviewed capabilities", () => { using var f = new Fixture(); var r = f.Call("connection.health", new { }, new { projectName = "SENSITIVE", capabilities = new[] { "export.raw" } }); Check(r.Ok); var s = r.Data!.Value.GetRawText(); Check(!s.Contains("SENSITIVE") && !s.Contains("export.raw") && !s.Contains("query.features")); }),
    ("extension output secret value blocked", () => { using var f = new Fixture(new FakeAdapter(output: new { value = "SENSITIVE" })); Check(!f.Call("extension.test", new { }, new { }).Ok); }),
    ("extension output secret key blocked", () => { using var f = new Fixture(new FakeAdapter(output: new Dictionary<string, bool> { ["SENSITIVE"] = true })); Check(!f.Call("extension.test", new { }, new { }).Ok); }),
    ("extension utility failure blocks output", () => { using var f = new Fixture(new FakeAdapter(utility: false)); Check(!f.Call("extension.test", new { }, new { }).Ok); }),
    ("reviewed extension works without editing dispatcher gateway", () => { using var f = new Fixture(new FakeAdapter()); Check(f.Call("extension.test", new { }, new { }).Ok); }),
    ("duplicate adapter and built-in override rejected", () => { using var f = new Fixture(); Throws(() => new PrivacyGateway(f.Vault, f.Path, [new FakeAdapter(), new FakeAdapter()])); Throws(() => new PrivacyGateway(f.Vault, f.Path, [new FakeAdapter(operation: "layers.list")])); }),
    ("invalid extension version rejected", () => { using var f = new Fixture(); Throws(() => new PrivacyGateway(f.Vault, f.Path, [new FakeAdapter(version: 2)])); }),
    ("bad policy values rejected", () => { Throws(() => new PrivacyParameters("../../raw").Validate()); Throws(() => new PrivacyParameters(HandleLifetimeMinutes: 0).Validate()); Throws(() => new TableReleasePolicy(MaximumAbsoluteError: double.NaN).Validate()); }),
    ("missing provisioning blocks without calling ArcGIS", () => { using var f = new Fixture(); using var host = new GeoVaultHost(f.Directory); var calls = 0; var r = host.DispatchAsync(BridgeRequest.Create("layers.list", "test"), ct => Task.FromResult("project"), (q, ct) => { calls++; return Task.FromResult(BridgeResponse.Success(q.RequestId, Layers())); }, default).GetAwaiter().GetResult(); Check(!r.Ok && calls == 0); }),
    ("host revokes handles on project switch", () => { using var f = new Fixture(); using var host = new GeoVaultHost(f.Directory, keyProvider: new SyntheticKeyProvider()); var project = "project1"; var calls = 0; Task<BridgeResponse> Local(BridgeRequest q, CancellationToken ct) { calls++; return Task.FromResult(BridgeResponse.Success(q.RequestId, q.Operation == "layers.list" ? (object)Layers() : new ZoomResult(true))); } var first = host.DispatchAsync(BridgeRequest.Create("layers.list", "test"), ct => Task.FromResult(project), Local, default).GetAwaiter().GetResult(); Check(first.Ok); var h = first.Data!.Value.GetProperty("layers")[0].GetProperty("uri").GetString(); project = "project2"; var second = host.DispatchAsync(BridgeRequest.Create("map_view.zoom_to_layer", "test", new { layerUri = h }), ct => Task.FromResult(project), Local, default).GetAwaiter().GetResult(); Check(!second.Ok && calls == 1); }),
    ("host suppresses concurrent project switch response", () => { using var f = new Fixture(); using var host = new GeoVaultHost(f.Directory, keyProvider: new SyntheticKeyProvider()); var project = "project1"; var r = host.DispatchAsync(BridgeRequest.Create("layers.list", "test"), ct => Task.FromResult(project), (q, ct) => { project = "project2"; return Task.FromResult(BridgeResponse.Success(q.RequestId, Layers())); }, default).GetAwaiter().GetResult(); Check(!r.Ok); }),
    ("host zeros provided master after derivation", () => { using var f = new Fixture(); var keys = new SyntheticKeyProvider(); using var host = new GeoVaultHost(f.Directory, keyProvider: keys); var r = host.DispatchAsync(BridgeRequest.Create("layers.list", "test"), ct => Task.FromResult("p"), (q, ct) => Task.FromResult(BridgeResponse.Success(q.RequestId, Layers())), default).GetAwaiter().GetResult(); Check(r.Ok && keys.LastKey!.All(b => b == 0)); }),
    ("numeric utility rejects precision destruction", () => Throws(() => UtilityGuard.ValidateNumbers([0.001, 0.002], [0, 0], 0.0001))),
    ("numeric utility rejects nonfinite", () => Throws(() => UtilityGuard.ValidateNumbers([double.NaN], [0], 1))),
    ("correlation utility rejects collapsed and reversed relationships", () => { Throws(() => UtilityGuard.ValidateCorrelation([1, 2, 3], [2, 4, 6], [0, 0, 0], [0, 0, 0], 0.01)); Throws(() => UtilityGuard.ValidateCorrelation([1, 2, 3], [2, 4, 6], [1, 2, 3], [6, 4, 2], 0.01)); }),
    ("correlation utility preserves accepted relationship", () => UtilityGuard.ValidateCorrelation([1, 2, 3], [2, 4, 6], [1, 2, 3], [2, 4, 6], 0.01)),
    ("table defaults suppress all sensitive classes", () => { using var f = new Fixture(); var rows = Rows(); var packet = ClassifiedTableSanitizer.Sanitize(rows, [new("id", DataClass.Entity), new("number", DataClass.Number), new("date", DataClass.Date), new("secret", DataClass.Secret), new("coords", DataClass.Coordinate), new("path", DataClass.Path), new("unknown", DataClass.Unknown)], new(MinimumRows: 2), f.Vault, "dataset"); var s = packet.GetRawText(); Check(!s.Contains("SENSITIVE") && !s.Contains("2026") && !s.Contains("1.234")); Check(packet.GetProperty("columns").GetArrayLength() == 1); }),
    ("table rejects insufficient rows", () => { using var f = new Fixture(); Throws(() => ClassifiedTableSanitizer.Sanitize(Rows(), [new("id", DataClass.Entity)], new(), f.Vault, "dataset")); }),
    ("explicit numeric and relative date release", () => { using var f = new Fixture(); var p = ClassifiedTableSanitizer.Sanitize(Rows(), [new("number", DataClass.Number), new("date", DataClass.Date)], new(MinimumRows: 2, AllowNumericRelease: true, AllowRelativeDates: true), f.Vault, "dataset"); var cols = p.GetProperty("columns"); Check(cols[0].GetProperty("values")[0].GetDouble() == 1.23); Check(cols[1].GetProperty("values")[1].GetInt32() == 2); Check(!p.GetRawText().Contains("2026")); }),
    ("table rejects utility failure", () => { using var f = new Fixture(); Throws(() => ClassifiedTableSanitizer.Sanitize(Rows(), [new("number", DataClass.Number)], new(MinimumRows: 2, NumericDecimals: 0, MaximumAbsoluteError: 0.001, AllowNumericRelease: true), f.Vault, "dataset")); }),
    ("cancellation is propagated", () => { using var f = new Fixture(); using var cts = new CancellationTokenSource(); cts.Cancel(); var cancelled = false; try { f.Gateway.DispatchAsync(BridgeRequest.Create("layers.list", "test"), (q, ct) => Task.FromCanceled<BridgeResponse>(ct), cts.Token).GetAwaiter().GetResult(); } catch (OperationCanceledException) { cancelled = true; } Check(cancelled); })
};

int failed = 0;
foreach (var test in tests)
{
    try { test.Run(); Console.WriteLine("PASS " + test.Name); }
    catch (Exception ex) { failed++; Console.WriteLine("FAIL " + test.Name + ": " + ex.GetType().Name); }
}
Console.WriteLine($"{tests.Count - failed}/{tests.Count} passed; Windows DPAPI and ArcGIS SDK integration require Windows acceptance.");
return failed == 0 ? 0 : 1;

static byte[] TestKey() => Enumerable.Range(0, 32).Select(x => (byte)x).ToArray(); // Synthetic fixture ONLY.
static VaultCipher Cipher() => new(TestKey(), "project", "codex", "session");
static void Check(bool condition) { if (!condition) throw new Exception("Assertion failed."); }
static void Throws(Action action) { try { action(); } catch { return; } throw new Exception("Expected rejection."); }
static LayerListResult Layers() => new([new("SENSITIVE-layer", "SENSITIVE-name", "SENSITIVE-long", "FeatureLayer", null, 0, true, true)]);
static IReadOnlyList<IReadOnlyDictionary<string, JsonElement>> Rows() => new[] { 0, 1 }.Select(i => (IReadOnlyDictionary<string, JsonElement>)new Dictionary<string, JsonElement>
{
    ["id"] = JsonSerializer.SerializeToElement("SENSITIVE-person-" + i),
    ["number"] = JsonSerializer.SerializeToElement(1.234 + i),
    ["date"] = JsonSerializer.SerializeToElement(i == 0 ? "2026-09-01" : "2026-09-03"),
    ["secret"] = JsonSerializer.SerializeToElement("SENSITIVE-secret"),
    ["coords"] = JsonSerializer.SerializeToElement("SENSITIVE-coordinate"),
    ["path"] = JsonSerializer.SerializeToElement("SENSITIVE-path"),
    ["unknown"] = JsonSerializer.SerializeToElement("SENSITIVE-unknown")
}).ToArray();

sealed class FakeClock : TimeProvider
{
    private DateTimeOffset _now = new(2026, 1, 1, 0, 0, 0, TimeSpan.Zero);
    public override DateTimeOffset GetUtcNow() => _now;
    public void Advance(TimeSpan interval) => _now += interval;
}

sealed class SyntheticKeyProvider : ILocalKeyProvider
{
    public byte[]? LastKey;
    public (byte[] MasterKey, PrivacyParameters Parameters) Load()
    {
        LastKey = RandomNumberGenerator.GetBytes(32);
        return (LastKey, new PrivacyParameters());
    }
}

sealed class Fixture : IDisposable
{
    public string Directory { get; } = System.IO.Path.Combine(System.IO.Path.GetTempPath(), "geovault-test-" + Guid.NewGuid().ToString("N"));
    public string Path => System.IO.Path.Combine(Directory, "test.gvlt");
    public TokenVault Vault { get; } = new(new VaultCipher(Enumerable.Range(0, 32).Select(x => (byte)x).ToArray(), "project", "codex", "session"), TimeSpan.FromMinutes(30));
    public PrivacyGateway Gateway { get; }
    public int Calls;
    public BridgeRequest? LastRequest;
    public Fixture(IPrivacyOperationAdapter? adapter = null)
    {
        System.IO.Directory.CreateDirectory(Directory);
        Gateway = new(Vault, Path, adapter is null ? [] : [adapter]);
    }
    public BridgeResponse Call(string operation, object arguments, object result) => Gateway.DispatchAsync(
        BridgeRequest.Create(operation, "test-auth", arguments), (request, ct) =>
        {
            Calls++; LastRequest = request;
            return Task.FromResult(BridgeResponse.Success(request.RequestId, result));
        }, default).GetAwaiter().GetResult();
    public void Dispose() { Vault.Dispose(); System.IO.Directory.Delete(Directory, true); }
}

sealed class FakeAdapter(string operation = "extension.test", object? output = null, bool utility = true, int version = 1) : IPrivacyOperationAdapter
{
    public int ContractVersion => version;
    public CapabilityDescriptor Capability => new(operation, "1.0", RiskLevel.R0, false, false, false, false);
    public IReadOnlySet<string> PublicOutputProperties => new HashSet<string> { "completed", "value" };
    public object Rehydrate(JsonElement anonymousArguments, TokenVault localVault) => new { };
    public object Sanitize(JsonElement localResult, TokenVault localVault) => output ?? new { completed = true };
    public bool ValidateUtility(JsonElement localResult, JsonElement safeResult) => utility;
}
