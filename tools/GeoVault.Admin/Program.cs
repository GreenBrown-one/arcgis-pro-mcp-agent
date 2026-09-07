using ArcGISProAgent.GeoVault;

// Run only by the human under the trusted Windows identity AFTER agent access ends.
if (args.Length is < 1 or > 3 || args[0] != "init")
{
    Console.Error.WriteLine("Usage: GeoVault.Admin init [codex|openai|claude|deepseek] [handleLifetimeMinutes]");
    return 2;
}
try
{
    var audience = args.Length >= 2 ? args[1] : "codex";
    var lifetime = args.Length == 3 ? int.Parse(args[2], System.Globalization.CultureInfo.InvariantCulture) : 30;
    ProtectedLocalStore.Initialize(ProtectedLocalStore.DefaultDirectory, new PrivacyParameters(audience, lifetime));
    Console.WriteLine("GeoVault initialized. Key material is never printed. Restart ArcGIS Pro.");
    return 0;
}
catch
{
    Console.Error.WriteLine("GeoVault initialization failed. Requires Windows; existing configuration is never overwritten.");
    return 1;
}
